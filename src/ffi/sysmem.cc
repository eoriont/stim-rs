// Physical memory on Windows. Kept in its own file so that <windows.h> and its macros stay away
// from the Stim headers.
#include <cstdint>

#if defined(_WIN32)
#ifndef NOMINMAX
#define NOMINMAX
#endif
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
#endif

namespace stimrs {
namespace guard {

/// Bytes of physical memory on Windows; 0 when unknown or on another system.
uint64_t windows_physical_memory_bytes() {
#if defined(_WIN32)
    MEMORYSTATUSEX status;
    status.dwLength = sizeof(status);
    if (GlobalMemoryStatusEx(&status)) {
        return static_cast<uint64_t>(status.ullTotalPhys);
    }
#endif
    return 0;
}

}  // namespace guard
}  // namespace stimrs
