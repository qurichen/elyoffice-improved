# Ely Windows window-coordinate fix

This directory comes from the AccessKit Windows 0.34.0 crate, built from [AccessKit commit c88605b](https://github.com/AccessKit/accesskit/tree/c88605b96d04431f9c3c792464a0f2f253480e94). The upstream Apache and MIT licenses are included.

An in-flight UI Automation callback may query coordinates after Windows destroys the window. Map `ERROR_INVALID_WINDOW_HANDLE` from `ClientToScreen` to `UIA_E_ELEMENTNOTAVAILABLE` and return it from the UI Automation entry points. The regression checks the same real Win32 handle before and after destruction.
