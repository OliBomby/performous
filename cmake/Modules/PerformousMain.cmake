# The CMake linker still owns SDL and the platform libraries. Compile
# the executable entry point against the same rlib as the static library
# and pass its object to that link. GoogleTest supplies its own main.
function(performous_main output directory target)
    set(flags)
    if(target)
        list(APPEND flags --target "${target}")
    endif()
    # Find dependency metadata for both traditional and split Cargo
    # layouts. The target directory can differ from the host for macros.
    foreach(base IN ITEMS "${directory}" "${cargo_dir}/release")
        list(APPEND flags "-Ldependency=${base}/deps")
        file(GLOB paths LIST_DIRECTORIES true "${base}/build/*/*/out")
        foreach(path IN LISTS paths)
            list(APPEND flags "-Ldependency=${path}")
        endforeach()
    endforeach()
    list(REMOVE_DUPLICATES flags)
    execute_process(COMMAND "${compiler}" --crate-name performous --edition=2024
        --emit=obj -O --extern "performous_core=${directory}/libperformous_core.rlib"
        ${flags} -o "${output}" "${source}"
        RESULT_VARIABLE status)
    if(NOT status EQUAL 0)
        message(FATAL_ERROR "Could not compile Rust main for ${directory}")
    endif()
endfunction()

if(targets)
    foreach(target IN LISTS targets)
        set(directory "${cargo_dir}/${target}/release")
        set(object "${directory}/performous-main.o")
        performous_main("${object}" "${directory}" "${target}")
        list(APPEND objects "${object}")
    endforeach()
    list(LENGTH objects count)
    if(count GREATER 1)
        execute_process(COMMAND "${lipo}" -create ${objects} -output "${main}"
            RESULT_VARIABLE status)
        if(NOT status EQUAL 0)
            message(FATAL_ERROR "Could not combine Rust main objects")
        endif()
    endif()
else()
    performous_main("${main}" "${cargo_dir}/release" "")
endif()
