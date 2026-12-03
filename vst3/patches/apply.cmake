# Apply the reviewed fix only to the pinned generated dependency checkout.
# Reconfiguration is idempotent; unexpected or partially patched sources fail
# closed instead of silently building a plugin with the old event behavior.
if(NOT IS_DIRECTORY "${WRAPPER_SOURCE_DIR}" OR NOT EXISTS "${PATCH_FILE}")
  message(FATAL_ERROR "Missing clap-wrapper checkout or patch file")
endif()

find_package(Git REQUIRED)
execute_process(
  COMMAND "${GIT_EXECUTABLE}" -C "${WRAPPER_SOURCE_DIR}" rev-parse HEAD
  RESULT_VARIABLE revision_result
  OUTPUT_VARIABLE revision
  OUTPUT_STRIP_TRAILING_WHITESPACE)
if(NOT revision_result EQUAL 0 OR
   NOT revision STREQUAL "eb8b1901defd9588fa4a5e66edb0d4c302760ff2")
  message(FATAL_ERROR "The VST3 event patch requires the pinned clap-wrapper v0.9.1 commit")
endif()

execute_process(
  COMMAND "${GIT_EXECUTABLE}" -C "${WRAPPER_SOURCE_DIR}" apply --reverse --check "${PATCH_FILE}"
  RESULT_VARIABLE already_applied
  OUTPUT_QUIET ERROR_QUIET)
if(already_applied EQUAL 0)
  message(STATUS "clap-wrapper: reviewed event-queue patch already applied")
  return()
endif()

execute_process(
  COMMAND "${GIT_EXECUTABLE}" -C "${WRAPPER_SOURCE_DIR}" apply --check "${PATCH_FILE}"
  RESULT_VARIABLE check_result
  ERROR_VARIABLE check_error)
if(NOT check_result EQUAL 0)
  message(FATAL_ERROR
    "clap-wrapper sources do not match the reviewed event patch. Use a clean dependency checkout.\n${check_error}")
endif()
execute_process(
  COMMAND "${GIT_EXECUTABLE}" -C "${WRAPPER_SOURCE_DIR}" apply "${PATCH_FILE}"
  RESULT_VARIABLE apply_result
  ERROR_VARIABLE apply_error)
if(NOT apply_result EQUAL 0)
  message(FATAL_ERROR "Could not apply the clap-wrapper event patch:\n${apply_error}")
endif()
message(STATUS "clap-wrapper: applied reviewed event-queue patch")
