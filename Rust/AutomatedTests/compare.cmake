# compare.cmake -- run the C and the Rust call test, compare the output.
#   cmake -DLAUNCH_APPL=... -DLAUNCH_FLAGS=... -DC_APP=... -DRUST_APP=... -P compare.cmake
foreach(app C RUST)
    execute_process(COMMAND ${LAUNCH_APPL} ${LAUNCH_FLAGS} ${${app}_APP}
        OUTPUT_VARIABLE out_${app} RESULT_VARIABLE rc)
    if(rc)
        message(FATAL_ERROR "${${app}_APP}: LaunchAPPL failed (${rc})")
    endif()
    file(WRITE ${${app}_APP}.out "${out_${app}}")
endforeach()
if(NOT out_C MATCHES "== end")
    message(FATAL_ERROR "C test did not finish:\n${out_C}")
endif()
if(NOT out_C STREQUAL out_RUST)
    execute_process(COMMAND diff ${C_APP}.out ${RUST_APP}.out)
    message(FATAL_ERROR "C and Rust differ (see above)")
endif()
message("OK")
