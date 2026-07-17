cmake_minimum_required(VERSION 3.25)

project(SwiftEditVideo
    VERSION 0.1.0
    DESCRIPTION "A user-friendly and professional video editor"
    LANGUAGES CXX
)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)
set(CMAKE_AUTOUIC ON)

# --- Dependencies ---

# Qt must be dynamically linked (LGPL compliance)
find_package(Qt6 6.7 REQUIRED COMPONENTS
    Core
    Gui
    Widgets
    Multimedia
    MultimediaWidgets
    OpenGLWidgets
    Svg
)

find_package(PkgConfig QUIET)

# FFmpeg (via vcpkg)
find_package(ffmpeg QUIET)
if(NOT ffmpeg_FOUND AND PkgConfig_FOUND)
    pkg_check_modules(FFMPEG IMPORTED_TARGET
        libavcodec libavformat libavutil
        libswscale libswresample libavfilter
    )
endif()

# OpenCV
find_package(OpenCV QUIET COMPONENTS core imgproc videoio)

# PortAudio
find_package(portaudio QUIET)
if(NOT portaudio_FOUND AND PkgConfig_FOUND)
    pkg_check_modules(PORTAUDIO IMPORTED_TARGET portaudio-2.0)
endif()

# MLT Framework
if(PkgConfig_FOUND)
    pkg_check_modules(MLT IMPORTED_TARGET mlt-7)
    pkg_check_modules(MLTPP IMPORTED_TARGET mlt++-7)
endif()

# --- Sources ---

set(SOURCES
    src/main.cpp
)

set(RESOURCES
    resources/resources.qrc
)

# --- Target ---

qt_add_executable(${PROJECT_NAME}
    ${SOURCES}
    ${RESOURCES}
)

target_include_directories(${PROJECT_NAME} PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/src
)

target_link_libraries(${PROJECT_NAME} PRIVATE
    Qt6::Core
    Qt6::Gui
    Qt6::Widgets
    Qt6::Multimedia
    Qt6::MultimediaWidgets
    Qt6::OpenGLWidgets
    Qt6::Svg
)

# Link optional dependencies
if(ffmpeg_FOUND)
    target_link_libraries(${PROJECT_NAME} PRIVATE ffmpeg::ffmpeg)
elseif(FFMPEG_FOUND)
    target_link_libraries(${PROJECT_NAME} PRIVATE PkgConfig::FFMPEG)
endif()

if(OpenCV_FOUND)
    target_link_libraries(${PROJECT_NAME} PRIVATE ${OpenCV_LIBS})
    target_include_directories(${PROJECT_NAME} PRIVATE ${OpenCV_INCLUDE_DIRS})
endif()

if(portaudio_FOUND)
    target_link_libraries(${PROJECT_NAME} PRIVATE portaudio)
elseif(PORTAUDIO_FOUND)
    target_link_libraries(${PROJECT_NAME} PRIVATE PkgConfig::PORTAUDIO)
endif()

if(MLT_FOUND AND MLTPP_FOUND)
    target_link_libraries(${PROJECT_NAME} PRIVATE PkgConfig::MLT PkgConfig::MLTPP)
endif()

# Feature flags
if(ffmpeg_FOUND OR FFMPEG_FOUND)
    target_compile_definitions(${PROJECT_NAME} PRIVATE HAS_FFMPEG)
endif()
if(OpenCV_FOUND)
    target_compile_definitions(${PROJECT_NAME} PRIVATE HAS_OPENCV)
endif()
if(portaudio_FOUND OR PORTAUDIO_FOUND)
    target_compile_definitions(${PROJECT_NAME} PRIVATE HAS_PORTAUDIO)
endif()
if(MLT_FOUND AND MLTPP_FOUND)
    target_compile_definitions(${PROJECT_NAME} PRIVATE HAS_MLT)
endif()

# --- Platform ---

if(WIN32)
    set_target_properties(${PROJECT_NAME} PROPERTIES WIN32_EXECUTABLE TRUE)
endif()

if(APPLE)
    set_target_properties(${PROJECT_NAME} PROPERTIES
        MACOSX_BUNDLE TRUE
        MACOSX_BUNDLE_BUNDLE_NAME "SwiftEdit Video"
        MACOSX_BUNDLE_BUNDLE_VERSION ${PROJECT_VERSION}
        MACOSX_BUNDLE_SHORT_VERSION_STRING ${PROJECT_VERSION}
    )
endif()

install(TARGETS ${PROJECT_NAME}
    BUNDLE DESTINATION .
    RUNTIME DESTINATION ${CMAKE_INSTALL_BINDIR}
)
