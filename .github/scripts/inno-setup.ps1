# Inno Setup 6 for build-release.bat, which asks for it in CI: most Windows runners have it, the others get it here.
if (-not (Test-Path "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe") -and -not (Get-Command ISCC.exe -ErrorAction SilentlyContinue)) {
  choco install innosetup -y --no-progress
  if ($LASTEXITCODE) { exit 1 }
}
