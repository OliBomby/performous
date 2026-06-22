rmdir /s /q build && mkdir build && cd build

cmake .. -DCMAKE_TOOLCHAIN_FILE="C:\Users\Olivier\Documents\GitHub\vcpkg\scripts\buildsystems\vcpkg.cmake" -DLibXML++_LIBRARY="C:/Users/Olivier/Documents/GitHub/vcpkg/installed/x64-windows/lib/xml++-vc143-5.0.lib" -DCMAKE_MSVC_RUNTIME_LIBRARY="MultiThreadedDLL"

cmake --build . --config Release --target performous -- /v:m /clp:WarningCodes=0 /p:SelectedWarnings=""

cd ..