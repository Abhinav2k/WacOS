# AuthUX lock screen build and validation

WacOS preview opens the Rust lock-screen renderer without locking the session. Real lock requests use Windows locking. The optional AuthUX companion supplies the sign-in appearance after Windows starts, including at sign-in after reboot. It does not change firmware or the boot loader.

## Build inputs

- Use the AuthUX source corresponding to the release and initialize its `dui70` submodule. The WacOS patches target the source distributed as `AuthUX-source-35f6109`.
- Install Visual Studio C++ Build Tools with the Windows SDK and MSBuild. Use an x64 Windows build environment.
- Run `tools/aplicar-patch-authux.ps1 -AuthUXRoot <source-directory>` to apply the companion patches, restore NuGet packages and build `DUser`, `DirectUI` and AuthUX (`Release.GE|x64`). The script modifies the companion checkout. Keep it separate from other work. Use `-MSBuildPath <path-to-MSBuild.exe>` when Visual Studio is not discoverable through `vswhere`.
- The companion's `dist-wacos` directory must also contain its installer, uninstaller, recovery scripts, `authux-logon.exe`, credits and license. The patch script updates the DLL in an existing directory; it does not build or create these auxiliary files. Verify their provenance and versions before packaging.
- Package with `tools/empacotar.ps1 -AuthUX <source-directory>/dist-wacos` alongside the normal Rust release build. The package includes AuthUX only when the supplied directory contains its installer.
- Keep the corresponding GPL source and license available with any distributed AuthUX binary. Verify third-party asset licensing separately.

## Release checks

The companion redirects internal Windows sign-in components. Microsoft does not guarantee those interfaces across Windows updates. Keep AuthUX opt-in and validate each supported Windows build in an isolated VM.

Test fresh install, reboot, lock/unlock, native recovery access, Windows Hello and password sign-in, update, uninstall, and offline recovery. Test local and Microsoft accounts separately. Include BitLocker recovery preparation where applicable.

Before distributing the installer, audit the permissions and reparse points of every directory and file used by SYSTEM tasks, including `C:\AuthUX-backup` and `C:\ProgramData\AuthUX`. Existing installations require a safe migration and rollback strategy. Do not run privileged code from user-writable locations. A successful DLL load or Rust test does not establish sign-in safety.
