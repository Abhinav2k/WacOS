# Atualiza os nomes automáticos já guardados pelo MyDockFinder depois de instalar os recursos localizados.
# Execute com o MyDockFinder fechado para que ele recarregue os arquivos e não sobrescreva a migração.
param(
    [Parameter(Mandatory)][string]$DockDirectory,
    [Parameter(Mandatory)][string]$BinDirectory
)
$ErrorActionPreference = 'Stop'
$DockDirectory = (Resolve-Path -LiteralPath $DockDirectory).Path
$BinDirectory = (Resolve-Path -LiteralPath $BinDirectory).Path
$running = Get-Process -Name Dock_64, MyDock -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -and [IO.Path]::GetDirectoryName($_.Path) -eq $DockDirectory }
if ($running) { throw 'Feche o MyDockFinder antes de atualizar os nomes guardados.' }

$names = @{}
Get-ChildItem -LiteralPath $BinDirectory -Filter 'WacOS*.exe' | ForEach-Object {
    $description = $_.VersionInfo.FileDescription
    if ($description -and $description -ne $_.BaseName) { $names[$_.BaseName] = $description }
}

function Save-Names([string]$Path, [string]$Before, [string]$After) {
    if ($Before -ceq $After) { return }
    # File.Replace mantém uma cópia exata e troca o arquivo inteiro numa operação.
    $temporary = "$Path.$([guid]::NewGuid().ToString('N')).tmp"
    $backup = "$Path.wacos-$([guid]::NewGuid().ToString('N')).bak"
    $bytes = [IO.File]::ReadAllBytes($Path)
    $encoding = [Text.UTF8Encoding]::new($false)
    if ($bytes.Length -ge 2 -and $bytes[0] -eq 0xff -and $bytes[1] -eq 0xfe) {
        $encoding = [Text.UnicodeEncoding]::new($false, $true)
    } elseif ($bytes.Length -ge 2 -and $bytes[0] -eq 0xfe -and $bytes[1] -eq 0xff) {
        $encoding = [Text.UnicodeEncoding]::new($true, $true)
    } elseif ($bytes.Length -ge 3 -and $bytes[0] -eq 0xef -and $bytes[1] -eq 0xbb -and $bytes[2] -eq 0xbf) {
        $encoding = [Text.UTF8Encoding]::new($true)
    }
    try {
        [IO.File]::WriteAllText($temporary, $After, $encoding)
        [IO.File]::Replace($temporary, $Path, $backup)
        Write-Host "Nomes atualizados em $Path"
    } finally {
        if (Test-Path -LiteralPath $temporary) { Remove-Item -LiteralPath $temporary }
    }
}

$renames = @()
$pinned = Join-Path $DockDirectory 'launchpad\Pinned'
if (Test-Path -LiteralPath $pinned) {
    $links = New-Object -ComObject WScript.Shell
    Get-ChildItem -LiteralPath $pinned -Filter 'WacOS*.lnk' | ForEach-Object {
        $shortcut = $links.CreateShortcut($_.FullName)
        $stem = [IO.Path]::GetFileNameWithoutExtension($shortcut.TargetPath)
        if (!$names.ContainsKey($stem) -or $_.BaseName -ine $stem) { return }
        $localized = Join-Path $pinned ($names[$stem] + '.lnk')
        if ((Test-Path -LiteralPath $localized) -and (Get-FileHash -LiteralPath $localized).Hash -ne (Get-FileHash -LiteralPath $_.FullName).Hash) { return }
        # Primeiro cria o novo caminho. As referências antigas continuam válidas até todos os
        # caches terem sido atualizados. O original fica guardado fora da pasta que o Dock enumera.
        if (!(Test-Path -LiteralPath $localized)) { Copy-Item -LiteralPath $_.FullName -Destination $localized }
        $renames += [pscustomobject]@{ Before = $_.FullName; After = $localized }
    }
}
foreach ($cache in @(Get-ChildItem -LiteralPath $DockDirectory -Filter 'padconfig*.xml') + @(Get-Item -LiteralPath (Join-Path $DockDirectory 'ico.ini') -ErrorAction SilentlyContinue)) {
    $before = [IO.File]::ReadAllText($cache.FullName)
    $after = $before
    foreach ($rename in $renames) {
        $after = [regex]::Replace($after, [regex]::Escape($rename.Before), [Text.RegularExpressions.MatchEvaluator]{ param($m) $rename.After }, [Text.RegularExpressions.RegexOptions]::IgnoreCase)
        $oldLabel = [IO.Path]::GetFileNameWithoutExtension($rename.Before)
        $newLabel = [Security.SecurityElement]::Escape([IO.Path]::GetFileNameWithoutExtension($rename.After))
        $after = $after.Replace(">$oldLabel<", ">$newLabel<")
    }
    Save-Names $cache.FullName $before $after
}
if ($renames.Count -gt 0) {
    $originals = Join-Path $DockDirectory ('wacos-shortcuts-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $originals | Out-Null
    foreach ($rename in $renames) {
        Move-Item -LiteralPath $rename.Before -Destination $originals
        Write-Host "Atalho localizado $($rename.After)"
    }
}

$ini = Join-Path $DockDirectory 'ico.ini'
if (Test-Path -LiteralPath $ini) {
    $before = [IO.File]::ReadAllText($ini)
    $after = [regex]::Replace($before, '(?ms)^\[ico\d+\]\r?\n.*?(?=^\[|\z)', {
        param($section)
        $exe = [regex]::Match($section.Value, '(?mi)^appname=(WacOS[^\r\n]+)\.exe\r?$')
        if (!$exe.Success) { return $section.Value }
        $stem = $exe.Groups[1].Value
        if (!$names.ContainsKey($stem)) { return $section.Value }
        $tag = [regex]::Match($section.Value, '(?mi)^tag=([^\r\n]*)')
        if ($tag.Groups[1].Value -ine $stem -and $tag.Groups[1].Value -ine "$stem.exe") { return $section.Value }
        return $section.Value.Remove($tag.Groups[1].Index, $tag.Groups[1].Length).Insert($tag.Groups[1].Index, $names[$stem])
    })
    Save-Names $ini $before $after
}

Get-ChildItem -LiteralPath $DockDirectory -Filter 'padconfig*.xml' | ForEach-Object {
    $before = [IO.File]::ReadAllText($_.FullName)
    # Preserva integralmente a estrutura e a formatação usadas pelo leitor do MyDockFinder.
    $after = [regex]::Replace($before, '(<ico\d+\b[^>]*\bpath="([^"]+)"[^>]*>)([^<]*)(</ico\d+>)', {
        param($entry)
        $path = [Net.WebUtility]::HtmlDecode($entry.Groups[2].Value)
        $stem = [IO.Path]::GetFileNameWithoutExtension($path)
        $label = [Net.WebUtility]::HtmlDecode($entry.Groups[3].Value)
        if (!$names.ContainsKey($stem) -or ($label -ine $stem -and $label -ine "$stem.exe")) { return $entry.Value }
        return $entry.Groups[1].Value + [Security.SecurityElement]::Escape($names[$stem]) + $entry.Groups[4].Value
    })
    Save-Names $_.FullName $before $after
}
