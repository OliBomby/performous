#include "assets.hh"
#include "image.hh"
#include "log.hh"

#include <jpeglib.h>
#include <webp/decode.h>

#include <string>
#include <cstring>
#include <csetjmp>

namespace {
	rust::Vec<std::uint8_t> readFile(fs::path const& filename) {
		try {
			return assets::read_file(assets::bytes(filename.u8string()));
		} catch (std::exception const&) {
			throw std::runtime_error("File cannot be read: " + filename.string());
		}
	}

	struct my_jpeg_error_mgr {
		struct jpeg_error_mgr pub;	/* "public" fields */
		jmp_buf setjmp_buffer;	/* for return to caller */
	};

	typedef struct my_jpeg_error_mgr * my_jpeg_error_mgr_ptr;

	static inline void my_jpeg_error_exit(j_common_ptr cinfo) {
		my_jpeg_error_mgr_ptr myerr = (my_jpeg_error_mgr_ptr) cinfo->err;
		(*cinfo->err->output_message) (cinfo);
		longjmp(myerr->setjmp_buffer, 1);
	}

	#if JPEG_LIB_VERSION < 80 && !defined(MEM_SRCDST_SUPPORTED)
	// Implementation of jpeg_mem_src from
	// http://stackoverflow.com/questions/5280756/libjpeg-ver-6b-jpeg-stdio-src-vs-jpeg-mem-src

	/* Read JPEG image from a memory segment */
	static void init_source(j_decompress_ptr /*cinfo*/) {}
	static boolean fill_input_buffer(j_decompress_ptr /*cinfo*/) {
		//ERREXIT(cinfo, JERR_INPUT_EMPTY);
		return true;
	}
	static void skip_input_data(j_decompress_ptr cinfo, long num_bytes) {
		auto src = static_cast<jpeg_source_mgr*>(cinfo->src);
		if (num_bytes > 0) {
			src->next_input_byte += num_bytes;
			src->bytes_in_buffer -= num_bytes;
		}
	}
	static void term_source(j_decompress_ptr /*cinfo*/) {}
	static void jpeg_mem_src(j_decompress_ptr cinfo, void* buffer, long nbytes) {
		if (!cinfo->src) {   /* first time for this JPEG object? */
			cinfo->src = static_cast<jpeg_source_mgr*>(
			  (*cinfo->mem->alloc_small) ((j_common_ptr)cinfo, JPOOL_PERMANENT, sizeof(jpeg_source_mgr))
			);
		}
		auto src = static_cast<jpeg_source_mgr*>(cinfo->src);
		src->init_source = init_source;
		src->fill_input_buffer = fill_input_buffer;
		src->skip_input_data = skip_input_data;
		src->resync_to_restart = jpeg_resync_to_restart; /* use default method */
		src->term_source = term_source;
		src->bytes_in_buffer = nbytes;
		src->next_input_byte = static_cast<JOCTET*>(buffer);
	}
	#endif
}

void loadPNG(Bitmap& bitmap, fs::path const& filename) {
	SpdLogger::debug(LogSystem::IMAGE, "Loading PNG file, path={}", filename);
	// A hack to assume linear premultiplied data if file extension is .premul.png (used for cached SVGs)
	if (filename.stem().extension() == "premul") bitmap.linearPremul = true;
	try {
		auto png = images::open_png(assets::bytes(filename.u8string()));
		auto size = png->size();
		bitmap.resize(size.width, size.height);
		png->decode({bitmap.buf.data(), bitmap.buf.size()});
	} catch (std::exception const&) {
		bitmap = Bitmap();
		throw std::runtime_error("Reading PNG failed");
	}
}

void loadJPEG(Bitmap& bitmap, fs::path const& filename) {
	SpdLogger::debug(LogSystem::IMAGE, "Loading JPEG file, path={}", filename);
	bitmap.fmt = pix::Format::RGB;
	struct my_jpeg_error_mgr jerr;
	auto data = readFile(filename);
	jpeg_decompress_struct cinfo;
	cinfo.err = jpeg_std_error(&jerr.pub);
	jerr.pub.error_exit = my_jpeg_error_exit;
	if (setjmp(jerr.setjmp_buffer)) {
		jpeg_destroy_decompress(&cinfo);
		throw std::runtime_error("Error in libjpeg when decoding " + filename.string());
	}
	jpeg_create_decompress(&cinfo);
	try {
		jpeg_mem_src(&cinfo, data.data(), static_cast<long unsigned>(data.size()));
		if (jpeg_read_header(&cinfo, TRUE) != JPEG_HEADER_OK) throw std::runtime_error("Cannot read header of " + filename.string());
		if (cinfo.num_components == 1) {
			cinfo.out_color_space = JCS_RGB;  // Monochrome images will be promoted to RGB (wasteful, but simple)
		}
		jpeg_start_decompress(&cinfo);
		bitmap.resize(cinfo.output_width, cinfo.output_height);
		unsigned stride = (bitmap.width * 3 + 3) & ~3u;  // Number of bytes per row (word-aligned)
		unsigned char* ptr = &bitmap.buf[0];
		while (cinfo.output_scanline < bitmap.height) {
			jpeg_read_scanlines(&cinfo, &ptr, 1);
			ptr += stride;
		}
	} catch (...) {
		jpeg_destroy_decompress(&cinfo);  // C++ exceptions (bad header, oversized image) bypass the setjmp handler
		throw;
	}
	jpeg_destroy_decompress(&cinfo);
}

void loadWEBP(Bitmap& bitmap, fs::path const& filename) {
	SpdLogger::debug(LogSystem::IMAGE, "Loading WEBP file, path={}", filename);
	auto data = readFile(filename);
	int width, height;
	if (!WebPGetInfo(data.data(), data.size(), &width, &height) || width <= 0 || height <= 0)
		throw std::runtime_error("Failed Checking WEBP file");
	bitmap.resize(static_cast<unsigned>(width), static_cast<unsigned>(height));
	if (!WebPDecodeRGBAInto(data.data(), data.size(), bitmap.buf.data(), bitmap.buf.size(), width * 4))
		throw std::runtime_error("Failed Decoding WEBP file");
}

ImageType getImageType(fs::path const& path) {
	return images::identify(assets::bytes(path.u8string()));
}

std::string getImageMimeType(fs::path const& path) {
	return std::string(images::mime(getImageType(path)));
}

void Bitmap::crop(unsigned width, unsigned height, unsigned x, unsigned y) {
	if (ptr) throw std::logic_error("Cannot Bitmap::crop foreign pointers.");
	auto channels = fmt == pix::Format::RGB || fmt == pix::Format::BGR ? 3 : 4;
	if (!images::crop({buf.data(), buf.size()}, {this->width, this->height},
		{x, y, width, height}, static_cast<std::uint8_t>(channels)))
		throw std::logic_error("Cannot crop to a size bigger then source image.");
	this->width = width;
	this->height = height;
}

void Bitmap::copyFromCairo(cairo_surface_t* surface) {
	unsigned width = static_cast<unsigned>(cairo_image_surface_get_width(surface));
	unsigned height = static_cast<unsigned>(cairo_image_surface_get_height(surface));
	resize(width, height);
	if (!buf.empty()) std::memcpy(buf.data(), cairo_image_surface_get_data(surface), buf.size());
}
