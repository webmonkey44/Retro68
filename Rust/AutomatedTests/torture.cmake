# torture.cmake -- run the torture tests on the Mac and on the build
# host, compare.
#   cmake -DLAUNCH_APPL=... -DLAUNCH_FLAGS=... -DAPP=... -DHOST=... -DWORK=... -P torture.cmake
execute_process(COMMAND ${CMAKE_COMMAND} -E env CARGO_TARGET_DIR=${WORK}
        cargo +${RUST_TOOLCHAIN} run -q --release
    WORKING_DIRECTORY ${HOST}
    OUTPUT_VARIABLE want RESULT_VARIABLE rc)
if(rc)
    message(FATAL_ERROR "torture/host failed (${rc})")
endif()
execute_process(COMMAND ${LAUNCH_APPL} ${LAUNCH_FLAGS} ${APP}
    OUTPUT_VARIABLE got RESULT_VARIABLE rc)
if(rc)
    message(FATAL_ERROR "${APP}: LaunchAPPL failed (${rc})")
endif()
file(WRITE ${APP}.out "${got}")
file(WRITE ${APP}.host "${want}")
if(NOT got STREQUAL want)
    execute_process(COMMAND diff ${APP}.host ${APP}.out)
    message(FATAL_ERROR "Mac and host differ (see above)")
endif()
message("OK")
