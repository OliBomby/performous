find_program(CARGO_EXECUTABLE cargo HINTS "$ENV{HOME}/.cargo/bin" "$ENV{USERPROFILE}/.cargo/bin" REQUIRED)

set(rust_dir "${CMAKE_BINARY_DIR}/cargo")
set(rust_output "${rust_dir}/release")
set(rust_env "CARGO_TARGET_DIR=${rust_dir}" "PERFORMOUS_DESKTOP=1")
set(ENABLE_WEBSERVER AUTO CACHE STRING "Use webserver")
set_property(CACHE ENABLE_WEBSERVER PROPERTY STRINGS AUTO ON OFF)
set(rust_args)
if(NOT ENABLE_WEBSERVER)
    list(APPEND rust_args --no-default-features)
endif()
if(MINGW AND CMAKE_SIZEOF_VOID_P EQUAL 8)
    # rustc looks for the target-prefixed dlltool on PATH when importing
    # Windows APIs. A cross toolchain may only be known to CMake.
    if(CMAKE_HOST_UNIX AND CMAKE_DLLTOOL)
        get_filename_component(mingw_bin "${CMAKE_DLLTOOL}" DIRECTORY)
        list(APPEND rust_env "PATH=${mingw_bin}:$ENV{PATH}")
    endif()
    set(rust_target x86_64-pc-windows-gnu)
    list(APPEND rust_args --target ${rust_target})
    set(rust_output "${rust_dir}/${rust_target}/release")
    list(APPEND rust_env
        "CXX_x86_64_pc_windows_gnu=${CMAKE_CXX_COMPILER}"
        "AR_x86_64_pc_windows_gnu=${CMAKE_AR}")
endif()

set(rust_lib "${rust_output}/${CMAKE_STATIC_LIBRARY_PREFIX}performous_core${CMAKE_STATIC_LIBRARY_SUFFIX}")
file(GLOB_RECURSE rust_sources CONFIGURE_DEPENDS "${CMAKE_SOURCE_DIR}/src/*.rs")
# Ninja must know which headers Cargo may replace before checking the
# C++ dependency files. Otherwise it can link objects built for an older ABI.
set(bridge_list "${CMAKE_SOURCE_DIR}/src/bridges.txt")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS "${bridge_list}")
file(STRINGS "${bridge_list}" bridges)
if(ENABLE_WEBSERVER)
    list(APPEND bridges src/http.rs)
endif()
set(bridge_headers)
foreach(bridge IN LISTS bridges)
    list(APPEND bridge_headers "${rust_dir}/cxxbridge/performous-core/${bridge}.h")
endforeach()
add_custom_command(OUTPUT "${rust_lib}"
    BYPRODUCTS ${bridge_headers}
    COMMAND "${CMAKE_COMMAND}" -E env ${rust_env} "${CARGO_EXECUTABLE}"
        build --lib --locked --release --target-dir "${rust_dir}" ${rust_args}
    WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}"
    DEPENDS "${bridge_list}" Cargo.toml Cargo.lock build.rs game/controllers-buttons.ii game/chrono.hh game/codec.hh game/song_fwd.hh ${rust_sources}
    COMMENT "Building Performous Rust core and C++ bindings"
    VERBATIM)
add_custom_target(performous_cargo DEPENDS "${rust_lib}")
add_library(performous_core INTERFACE)
add_dependencies(performous_core performous_cargo)
target_include_directories(performous_core SYSTEM INTERFACE "${rust_dir}/cxxbridge")
target_link_libraries(performous_core INTERFACE "${rust_lib}" ${CMAKE_DL_LIBS})
if(WIN32)
    target_link_libraries(performous_core INTERFACE ws2_32 userenv bcrypt ntdll advapi32 synchronization)
endif()
