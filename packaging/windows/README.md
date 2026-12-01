# Windows user-level installation

The install script uses the per-user `Add-AppxPackage` path and does not request elevation, provision all users, or modify machine-wide certificate stores. Whether Windows accepts a self-signed publisher certificate from the current-user trust store depends on the exact Windows package-install path and device policy; if it is rejected, the script stops without asking for admin credentials. A stable public code-signing identity is required for a dependable public release without a local trust step.

1. Extract the complete release ZIP to a folder.
2. Open PowerShell as the normal user and run:

   ```powershell
   powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Install-MarkdownVirtualPrinter.ps1
   ```

3. Select **Markdown Virtual Printer** in a print dialog and save the output as `.md`.

The installer attempts to trust the release's public signing certificate in `CurrentUser\TrustedPeople` and invokes `Add-AppxPackage`, which registers the app for the current account. It checks that the certificate subject matches the package publisher and never imports a private key. To remove the app and that release certificate from the current user, run:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\Uninstall-MarkdownVirtualPrinter.ps1
```

This prototype uses a self-signed certificate for sideload testing. Only run the script from a release ZIP you trust. Public distribution should use a stable, publicly trusted MSIX signing identity; organization policy may also disable sideloading. The virtual printer currently requires Windows 11 version 24H2 (build 26100) or later, and printer registration and end-to-end printing still need validation on a Windows host.
