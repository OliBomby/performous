# Modern Windows/Vcpkg compatibility patch
find_path(AUBIO_INCLUDE_DIR NAMES aubio/aubio.h)
find_library(AUBIO_LIBRARY NAMES aubio)

if(AUBIO_INCLUDE_DIR AND AUBIO_LIBRARY)
    set(Aubio_VERSION "0.4.9") # Sandbox baseline version
    add_library(aubio INTERFACE IMPORTED GLOBAL)
    target_include_directories(aubio INTERFACE ${AUBIO_INCLUDE_DIR})
    target_link_libraries(aubio INTERFACE ${AUBIO_LIBRARY})
    message(STATUS "Found Aubio natively via Vcpkg sandbox")
else()
    message(FATAL_ERROR "Could not find Aubio in the vcpkg layout.")
endif()