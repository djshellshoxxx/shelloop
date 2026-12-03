# Exercise the actual loadable plugin through the SDK's native host interfaces.
# Reuse the pinned SDK already supplied by clap-wrapper instead of fetching a
# second SDK or enabling its GUI/sample projects.
get_target_property(sdk_include_dirs base-sdk-vst3 INTERFACE_INCLUDE_DIRECTORIES)
list(GET sdk_include_dirs 0 sdk_root)
set(hosting_root "${sdk_root}/public.sdk/source/vst/hosting")

add_executable(shelloop_vst3_automation_host
  automation_host.cpp
  "${hosting_root}/module.cpp"
  "${hosting_root}/plugprovider.cpp"
  "${hosting_root}/connectionproxy.cpp"
  "${hosting_root}/hostclasses.cpp"
  "${hosting_root}/pluginterfacesupport.cpp"
  "${hosting_root}/eventlist.cpp"
  "${hosting_root}/parameterchanges.cpp")
target_link_libraries(shelloop_vst3_automation_host PRIVATE base-sdk-vst3)
add_dependencies(shelloop_vst3_automation_host shelloop_vst3)

if(APPLE)
  target_sources(shelloop_vst3_automation_host PRIVATE
    "${hosting_root}/module_mac.mm"
    "${sdk_root}/public.sdk/source/common/threadchecker_mac.mm")
  set_source_files_properties("${hosting_root}/module_mac.mm"
    PROPERTIES COMPILE_FLAGS "-fobjc-arc")
  target_link_libraries(shelloop_vst3_automation_host PRIVATE
    "-framework Cocoa" "-framework CoreFoundation")
  set(plugin_bundle "$<TARGET_BUNDLE_DIR:shelloop_vst3>")
elseif(WIN32)
  target_sources(shelloop_vst3_automation_host PRIVATE "${hosting_root}/module_win32.cpp")
  target_link_libraries(shelloop_vst3_automation_host PRIVATE shell32 ole32)
  if(MSVC)
    set_target_properties(shelloop_vst3_automation_host PROPERTIES
      MSVC_RUNTIME_LIBRARY "MultiThreaded$<$<CONFIG:Debug>:Debug>DLL")
  endif()
  set(plugin_bundle "$<TARGET_FILE:shelloop_vst3>")
else()
  target_sources(shelloop_vst3_automation_host PRIVATE "${hosting_root}/module_linux.cpp")
  target_link_libraries(shelloop_vst3_automation_host PRIVATE ${CMAKE_DL_LIBS} pthread stdc++fs)
  # Export only Itanium ABI new/delete operators for the Linux heap probe.
  # Keep the host SDK's other symbols private to avoid interposing plugin state.
  target_link_options(shelloop_vst3_automation_host PRIVATE
    "-Wl,--export-dynamic-symbol=_Zn*" "-Wl,--export-dynamic-symbol=_Zd*")
  set(plugin_bundle "${CMAKE_BINARY_DIR}/$<IF:$<CONFIG:Debug>,Debug,Release>/SHELLOOP.vst3")
endif()

add_test(NAME vst3_automation
  COMMAND shelloop_vst3_automation_host "${plugin_bundle}")
set_tests_properties(vst3_automation PROPERTIES TIMEOUT 60)

if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
  # SDK-owned storage can outlive an instance. This dedicated process checks
  # tracked pointers only after the module's actual static destruction.
  add_test(NAME vst3_lifecycle
    COMMAND shelloop_vst3_automation_host "${plugin_bundle}"
      repeated_instance_lifecycle_releases_cpp_allocations)
  foreach(control released retained)
    add_test(NAME vst3_lifecycle_${control}_control
      COMMAND "${CMAKE_COMMAND}"
        "-DHOST_EXECUTABLE=$<TARGET_FILE:shelloop_vst3_automation_host>"
        "-DPLUGIN_BUNDLE=${plugin_bundle}"
        "-DCONTROL=${control}"
        -P "${CMAKE_CURRENT_SOURCE_DIR}/verify_lifecycle_control.cmake")
    set_tests_properties(vst3_lifecycle_${control}_control PROPERTIES TIMEOUT 60)
  endforeach()
  set_tests_properties(vst3_lifecycle PROPERTIES TIMEOUT 60)
endif()
