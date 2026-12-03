# Require the specific late-check result, not merely any process failure.
# A bad invocation, missing binary or module-setup error cannot satisfy a
# deliberate-retention control. The released control also proves that the
# late verification actually ran instead of returning early with success.
if(CONTROL STREQUAL "released")
  set(case_name "cpp_lifecycle_probe_releases_late_allocation_control")
  set(expected_status "0")
  set(expected_report "PASS ${case_name}: tracked=1 released=1 live=0")
elseif(CONTROL STREQUAL "retained")
  set(case_name "cpp_lifecycle_probe_retained_allocation_control")
  set(expected_status "3")
  set(expected_report "FAIL ${case_name}: tracked=1 released=0 live=1")
else()
  message(FATAL_ERROR "Unknown lifecycle probe control: ${CONTROL}")
endif()

execute_process(
  COMMAND "${HOST_EXECUTABLE}" "${PLUGIN_BUNDLE}" "${case_name}"
  RESULT_VARIABLE status
  OUTPUT_VARIABLE output
  ERROR_VARIABLE error
  TIMEOUT 30)
set(report "${output}\n${error}")
string(REGEX MATCH "(^|[\r\n])${expected_report}([\r\n]|$)" expected_line "${report}")
if(NOT "${status}" STREQUAL "${expected_status}" OR expected_line STREQUAL "")
  message(FATAL_ERROR
    "Lifecycle ${CONTROL} control returned ${status}; expected ${expected_status} and '${expected_report}'.\n${report}")
endif()
message(STATUS "Verified lifecycle ${CONTROL} control: ${expected_report}")
