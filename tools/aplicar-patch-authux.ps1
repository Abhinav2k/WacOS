# Aplica o patch de personalização da Tela Bloqueada (HKLM\SOFTWARE\AuthUX) no repositório companheiro AuthUX,
# corrige os imports do dui70 no Windows 11 24H2/25H2/26300, compila AuthUX.dll (Release.GE|x64),
# valida o carregamento com LoadLibraryW (Err=0) e atualiza dist-wacos\AuthUX.dll para o tools\empacotar.ps1.
param(
    [string]$AuthUXRoot = ''
)
$ErrorActionPreference = 'Stop'
$toolsDir = $PSScriptRoot
$mainPatch = Join-Path $toolsDir 'authux-lock-screen-sync.patch'
$duiPatch  = Join-Path $toolsDir 'authux-dui70-win11.patch'

if (-not $AuthUXRoot) {
    $AuthUXRoot = @(
        (Join-Path $env:USERPROFILE 'Documents\AuthUX'),
        (Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'AuthUX')
    ) | Where-Object { Test-Path (Join-Path $_ 'AuthUX.sln') } | Select-Object -First 1
}
if (-not $AuthUXRoot -or -not (Test-Path (Join-Path $AuthUXRoot 'AuthUX.sln'))) {
    throw 'Pasta do repositório AuthUX (com AuthUX.sln) não encontrada. Passe -AuthUXRoot <caminho>.'
}
Write-Host "AuthUX: $AuthUXRoot" -ForegroundColor Cyan

# 1. Aplica o patch principal (idempotente)
$checkRev = & git -C $AuthUXRoot apply --reverse --check $mainPatch 2>&1
if ($LASTEXITCODE -eq 0) {
    Write-Host '  authux-lock-screen-sync.patch já aplicado.' -ForegroundColor DarkGray
} else {
    & git -C $AuthUXRoot apply --whitespace=nowarn $mainPatch
    if ($LASTEXITCODE -ne 0) { throw 'Falha ao aplicar authux-lock-screen-sync.patch' }
    Write-Host '  authux-lock-screen-sync.patch aplicado.' -ForegroundColor Green
}

# 2. Aplica o patch do submódulo dui70 (::IDuiBehavior* no Windows 11)
$duiDir = Join-Path $AuthUXRoot 'dui70'
if (Test-Path (Join-Path $duiDir 'DirectUI\Core\Element.h')) {
    $checkDui = & git -C $duiDir apply --reverse --check $duiPatch 2>&1
    if ($LASTEXITCODE -eq 0) {
        Write-Host '  authux-dui70-win11.patch já aplicado.' -ForegroundColor DarkGray
    } else {
        & git -C $duiDir apply --whitespace=nowarn $duiPatch
        if ($LASTEXITCODE -ne 0) { throw 'Falha ao aplicar authux-dui70-win11.patch' }
        Write-Host '  authux-dui70-win11.patch aplicado.' -ForegroundColor Green
    }
}

# 3. Localiza MSBuild (Visual Studio 2022+)
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$msbuild = if (Test-Path $vswhere) {
    & $vswhere -latest -requires Microsoft.Component.MSBuild -find 'MSBuild\**\Bin\MSBuild.exe' | Select-Object -First 1
} else { $null }
if (-not $msbuild) { throw 'MSBuild não encontrado (instale Visual Studio Build Tools / Desktop C++).' }

# 4. Compila dui70.lib e AuthUX.dll (Release.GE|x64)
& $msbuild (Join-Path $duiDir 'DirectUI\DirectUI.vcxproj') /p:Configuration=Release /p:Platform=x64 /m /v:minimal
if ($LASTEXITCODE -ne 0) { throw 'Falha ao compilar DirectUI (dui70.lib).' }
$builtLib = Join-Path $duiDir 'DirectUI\build\Release-x64\DirectUI\dui70.lib'
foreach ($dstLib in @(
    (Join-Path $duiDir 'build\Release-x64\DirectUI\dui70.lib'),
    (Join-Path $AuthUXRoot 'build\Release-x64\DirectUI\dui70.lib')
)) {
    New-Item -ItemType Directory -Force (Split-Path $dstLib -Parent) | Out-Null
    Copy-Item -Force $builtLib $dstLib
}

# Garante recompilação dos recursos authui*.xml
Get-ChildItem $AuthUXRoot -Recurse -Filter '*.rc' | ForEach-Object { $_.LastWriteTime = Get-Date }
& $msbuild (Join-Path $AuthUXRoot 'AuthUX.sln') /t:AuthUX /p:Configuration=Release.GE /p:Platform=x64 /p:BuildProjectReferences=false /m /v:minimal
if ($LASTEXITCODE -ne 0) { throw 'Falha ao compilar AuthUX.dll.' }

$dll = Join-Path $AuthUXRoot 'x64\Release.GE\AuthUX.dll'
if (-not (Test-Path $dll)) { throw "AuthUX.dll não encontrado em $dll" }

# 5. Valida LoadLibraryW (Err=0)
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public class AuthUxLoadTest { [DllImport("kernel32.dll", SetLastError=true, CharSet=CharSet.Unicode)] public static extern IntPtr LoadLibraryW(string p); [DllImport("kernel32.dll")] public static extern bool FreeLibrary(IntPtr h); }'
$h = [AuthUxLoadTest]::LoadLibraryW($dll)
$err = [System.Runtime.InteropServices.Marshal]::GetLastWin32Error()
if ($h -ne [IntPtr]::Zero) { [AuthUxLoadTest]::FreeLibrary($h) | Out-Null }
if ($h -eq [IntPtr]::Zero -or $err -ne 0) {
    throw "LoadLibraryW falhou em $dll (Err=$err)."
}
Write-Host "  LoadLibraryW ok (Err=0, $((Get-Item $dll).Length) bytes)" -ForegroundColor Green

# 6. Atualiza dist-wacos\AuthUX.dll para o empacotar.ps1
$distDir = Join-Path $AuthUXRoot 'dist-wacos'
if (Test-Path $distDir) {
    Copy-Item -Force $dll (Join-Path $distDir 'AuthUX.dll')
    Write-Host "  Copiado para $distDir\AuthUX.dll (pronto para tools\empacotar.ps1)." -ForegroundColor Cyan
}
