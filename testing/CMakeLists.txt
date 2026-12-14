cmake_minimum_required(VERSION 3.24)
include(GoogleTest)

set(SOURCE_FILES
	"analyzertest.cc"
	"colortest.cc"
	"configitemtest.cc"
	"cycletest.cc"
	"danceenginetest.cc"
	"decoderreadertest.cc"
	"fixednotegraphscalertest.cc"
	"gamerecordertest.cc"
	"gamereplay.cc"
	"gamereplaytest.cc"
	"guitarenginetest.cc"
	"hiscoretest.cc"
	"microphones_test.cc"
	"midifiletest.cc"
	"notegraphscalerfactorytest.cc"
	"playlisttest.cc"
	"playerstest.cc"
	"songitemstest.cc"
	"songparserfactorytest.cc"
	"smsongparsertest.cc"
	"txtsongparsertest.cc"
	"ringbuffertest.cc"
	"utiltest.cc"
	"xmlsongparsertest.cc"
	"imagetypetest.cc"
	"texturejobqueuetest.cc"

	"main.cc"
	"stubs.cc"
)
set(GAME_SOURCES
	"../game/analyzer.cc"
	"../game/color.cc"
	"../game/configitem.cc"
	"../game/danceengine.cc"
	"../game/ffmpeg.cc"
	"../game/fs.cc"
	"../game/guitarengine.cc"
	"../game/hiscore.cc"
	"../game/image.cc"
	"../game/log.cc"
	"../game/microphones.cc"
	"../game/platform.cc"
	"../game/playlist.cc"
	"../game/players.cc"
	"../game/util.cc"

	"../game/i18n.cc"
	"../game/midifile.cc"
	"../game/midiparser.cc"
	"../game/song.cc"
	"../game/songitems.cc"
	"../game/songparser-ini.cc"
	"../game/songparser-sm.cc"
	"../game/songparser-txt.cc"
	"../game/songparser-xml.cc"
	"../game/songparserfactory.cc"
	"../game/songparserutil.cc"
	"../game/unicode.cc"
)

set(GTEST_REQUIRED "")

if(BUILD_TESTS STREQUAL "ON")
	set(GTEST_REQUIRED "REQUIRED")
endif()

find_package(GTest ${GTEST_REQUIRED})

if(GTest_FOUND)
	message(STATUS "Testing enabled: Building test host")

	set(SOURCES ${SOURCE_FILES} ${HEADER_FILES} ${GAME_SOURCES})

	add_executable(performous_test ${SOURCES})
	target_link_libraries(performous_test PRIVATE performous_core)
	target_compile_definitions(performous_test PRIVATE REPLAY_DIR="${CMAKE_CURRENT_SOURCE_DIR}/replays")

	find_package(Boost 1.70 CONFIG REQUIRED COMPONENTS iostreams locale)
	target_link_libraries(performous_test PRIVATE Boost::boost Boost::iostreams Boost::locale)

	find_package(fmt 8.1 REQUIRED CONFIG)
	target_link_libraries(performous_test PRIVATE fmt::fmt)

	find_package(ICU 65 REQUIRED uc data i18n io)
	target_link_libraries(performous_test PRIVATE ICU::uc ICU::data ICU::i18n ICU::io)


	find_package(Ced REQUIRED)
	target_link_libraries(performous_test PRIVATE ced aubio)

	find_package(Json REQUIRED)
	target_include_directories(performous_test SYSTEM PRIVATE ${Json_INCLUDE_DIRS})

	find_package(Spdlog REQUIRED MODULE)

	target_link_libraries(performous_test PRIVATE GTest::gtest GTest::gtest_main GTest::gmock)

	target_compile_definitions(performous_test PRIVATE $<IF:$<NOT:$<BOOL:${SPDLOG_FMT_EXTERNAL_HO}>>,SPDLOG_FMT_EXTERNAL,SPDLOG_FMT_EXTERNAL_HO> FMT_USE_CONSTEXPR)
	target_link_libraries(performous_test PRIVATE $<IF:$<NOT:$<BOOL:${SPDLOG_FMT_EXTERNAL_HO}>>,fmt::fmt,fmt::fmt-header-only> spdlog::spdlog_header_only)

	target_include_directories(performous_test PRIVATE ".." "../game" "${Performous_BINARY_DIR}/game")

	if(PERFORMOUS_WERROR)
		target_compile_options(performous_test PUBLIC ${PERFORMOUS_WERROR_FLAG})
	endif()

	find_package(SDL2 REQUIRED)
	if (TARGET SDL2::SDL2)
		target_link_libraries(performous_test PRIVATE SDL2::SDL2)
	else()
		list(REMOVE_ITEM SDL2_LIBRARIES SDL2::SDL2main)
		target_link_libraries(performous_test PRIVATE ${SDL2_LIBRARIES})
	endif()
	target_include_directories(performous_test PRIVATE ${SDL2_INCLUDE_DIRS}) # Newer SDL versions have proper CMake targets making this unnecessary, but we can't take it for granted.

	if(APPLE)
	target_link_libraries(performous_test PRIVATE "-framework CoreFoundation")
	endif()

	gtest_discover_tests(performous_test PROPERTIES TEST_DISCOVERY_TIMEOUT 30)

	# The test host starts the real desktop logger before GoogleTest runs.
	# Directories at the log paths simulate unavailable files even as root.
	set(blocked_logs "${CMAKE_CURRENT_BINARY_DIR}/blocked-logs")
	file(MAKE_DIRECTORY "${blocked_logs}/infolog.txt" "${blocked_logs}/profiler.txt")
	add_test(NAME Logging.StartupWithUnavailableFiles
		COMMAND performous_test --gtest_list_tests
		WORKING_DIRECTORY "${blocked_logs}")

	# Media formats
	foreach(lib PangoCairo LibRSVG AVFormat SWResample SWScale ZLIB JPEG WebP)
		find_package(${lib} ${${lib}_REQUIRED_VERSION} REQUIRED)
		message(STATUS "${lib} includes: ${${lib}_INCLUDE_DIRS}")
		target_include_directories(performous_test SYSTEM PRIVATE ${${lib}_INCLUDE_DIRS})
		target_link_libraries(performous_test PRIVATE ${${lib}_LIBRARIES})
	endforeach(lib)


else()
	message(STATUS "Testing disabled: Package gtest missing")
endif()
