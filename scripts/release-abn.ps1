param(
  [switch]$CheckOnly
)

$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Set-Location -LiteralPath $repo

function Step([string]$Message) {
  Write-Host "`n=== $Message ===" -ForegroundColor Cyan
}

function Invoke-Checked([string]$Command, [string[]]$Arguments) {
  & $Command @Arguments
  if ($LASTEXITCODE -ne 0) { throw "Команда завершилась с кодом ${LASTEXITCODE}: $Command $($Arguments -join ' ')" }
}

function Get-WorkflowRunId([string]$Workflow, [string]$Commit) {
  for ($attempt = 1; $attempt -le 60; $attempt++) {
    $raw = & gh run list --workflow $Workflow --commit $Commit --limit 1 --json databaseId 2>$null
    if ($LASTEXITCODE -eq 0 -and $raw) {
      $runs = @($raw | ConvertFrom-Json)
      if ($runs.Count -gt 0 -and $runs[0].databaseId) { return [string]$runs[0].databaseId }
    }
    Write-Host "Ожидаю запуска '$Workflow' для коммита ($attempt/60)..."
    Start-Sleep -Seconds 10
  }
  throw "GitHub Actions не создал запуск '$Workflow' для коммита $Commit. Проверьте вкладку Actions."
}

try {
  Step 'Проверка окружения и репозитория'
  foreach ($tool in @('git', 'node', 'npm', 'cargo', 'gh')) {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { throw "Не найдена команда '$tool'. Установите её и повторите запуск." }
  }
  Invoke-Checked git @('rev-parse', '--is-inside-work-tree')
  $branch = (& git branch --show-current).Trim()
  if ($LASTEXITCODE -ne 0) { throw 'Не удалось определить текущую ветку.' }
  if ($branch -ne 'migration') { throw "Сейчас выбрана ветка '$branch'. Переключитесь на migration и повторите запуск." }
  Invoke-Checked gh @('auth', 'status')
  Invoke-Checked git @('fetch', 'origin', 'migration', '--tags')

  $aheadBehind = (& git rev-list --left-right --count 'HEAD...origin/migration').Trim()
  if ($LASTEXITCODE -ne 0) { throw 'Не удалось сравнить migration с origin/migration.' }
  $counts = @($aheadBehind -split '\s+')
  if ($counts.Count -ne 2) { throw "Не удалось разобрать расхождение веток: $aheadBehind" }
  $ahead = [int]$counts[0]
  $behind = [int]$counts[1]
  if ($ahead -gt 0) { throw "В локальной migration есть $ahead неотправленных коммит(а/ов). Отправьте или разберите их отдельно, затем повторите запуск." }
  if ($behind -gt 0) {
    Write-Host "Локальная migration отстаёт на $behind коммит(а/ов); выполняю fast-forward..." -ForegroundColor Yellow
    Invoke-Checked git @('pull', '--ff-only', 'origin', 'migration')
  }
  $aheadBehind = (& git rev-list --left-right --count 'HEAD...origin/migration').Trim()
  $counts = @($aheadBehind -split '\s+')
  if ($LASTEXITCODE -ne 0 -or $counts.Count -ne 2 -or [int]$counts[0] -ne 0 -or [int]$counts[1] -ne 0) {
    throw "Не удалось синхронизировать migration с origin/migration (ahead/behind: $aheadBehind). Локальные изменения сохранены."
  }

  $changes = @(& git status --short --untracked-files=all)
  if ($LASTEXITCODE -ne 0) { throw 'Не удалось прочитать состояние файлов Git.' }
  if ($changes.Count -eq 0) { throw 'Нет изменений для релиза.' }
  Write-Host 'В коммит попадут следующие изменения:' -ForegroundColor Yellow
  $changes | ForEach-Object { Write-Host "  $_" }

  if ($CheckOnly) {
    Write-Host "`nПроверка завершена. Коммит и релиз не выполнялись." -ForegroundColor Green
    exit 0
  }

  $current = (Get-Content package.json -Raw | ConvertFrom-Json).version
  if ($current -notmatch '^\d+\.\d+\.\d+$') { throw "Некорректная версия в package.json: $current" }
  $tauriPath = Join-Path $repo 'src-tauri/tauri.conf.json'
  $tauriConfig = Get-Content -LiteralPath $tauriPath -Raw | ConvertFrom-Json
  $cargoVersionLine = Select-String -Path 'src-tauri/Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
  if (-not $cargoVersionLine) { throw 'Не удалось прочитать версию из Cargo.toml.' }
  $cargoVersion = $cargoVersionLine.Matches.Groups[1].Value
  if ($current -ne $tauriConfig.version -or $current -ne $cargoVersion) {
    throw "Версии не совпадают: package.json=$current, tauri.conf.json=$($tauriConfig.version), Cargo.toml=$cargoVersion. Исправьте версии перед продолжением."
  }
  $headVersion = ((& git show 'HEAD:package.json') | ConvertFrom-Json).version
  if ($LASTEXITCODE -ne 0) { throw 'Не удалось прочитать версию из последнего коммита.' }
  if ($current -ne $headVersion) {
    $version = $current
    Write-Host "Обнаружена незавершённая версия $version из предыдущей попытки; продолжаю с ней." -ForegroundColor Yellow
  } else {
    Write-Host "`nТекущая версия: $current"
    Write-Host 'Какую версию выпустить?'
    Write-Host '  1 — patch (например 0.1.2 -> 0.1.3)'
    Write-Host '  2 — minor (например 0.1.2 -> 0.2.0)'
    Write-Host '  3 — major (например 0.1.2 -> 1.0.0)'
    $choice = Read-Host 'Введите 1, 2 или 3'
    $parts = [int[]]($current.Split('.') | ForEach-Object { [int]$_ })
    switch ($choice) {
      '1' { $parts[2]++ }
      '2' { $parts[1]++; $parts[2] = 0 }
      '3' { $parts[0]++; $parts[1] = 0; $parts[2] = 0 }
      default { throw 'Выберите 1, 2 или 3.' }
    }
    $version = $parts -join '.'
  }
  $tag = "v$version"
  $existingTag = @(& git ls-remote --tags origin "refs/tags/$tag" "refs/tags/$tag^{}")
  if ($LASTEXITCODE -ne 0) { throw 'Не удалось проверить релизный тег на GitHub.' }
  if (($existingTag -join "`n").Trim()) { throw "Тег $tag уже существует. Для нового релиза выберите следующую версию." }

  Step "Обновление версии до $version"
  Invoke-Checked npm @('version', $version, '--no-git-tag-version', '--allow-same-version')
  $versionReplacement = '${1}' + $version + '${2}'
  $tauriText = [System.IO.File]::ReadAllText($tauriPath)
  $tauriVersionPattern = '(?m)(^\s*"version"\s*:\s*")[^"]+("\s*,?\s*$)'
  if (-not [regex]::IsMatch($tauriText, $tauriVersionPattern)) { throw 'Не удалось найти версию в tauri.conf.json.' }
  $tauriText = [regex]::Replace($tauriText, $tauriVersionPattern, $versionReplacement, 1)
  [System.IO.File]::WriteAllText($tauriPath, $tauriText, [System.Text.UTF8Encoding]::new($false))
  $cargoPath = Join-Path $repo 'src-tauri/Cargo.toml'
  $cargoText = [System.IO.File]::ReadAllText($cargoPath)
  $cargoVersionPattern = '(?m)(^version\s*=\s*")[^"]+("\s*$)'
  if (-not [regex]::IsMatch($cargoText, $cargoVersionPattern)) { throw 'Не удалось найти версию в Cargo.toml.' }
  $cargoText = [regex]::Replace($cargoText, $cargoVersionPattern, $versionReplacement, 1)
  [System.IO.File]::WriteAllText($cargoPath, $cargoText, [System.Text.UTF8Encoding]::new($false))

  Step 'Локальная сборка и проверка Rust'
  Invoke-Checked npm @('run', 'build')
  Invoke-Checked cargo @('check', '--manifest-path', 'src-tauri/Cargo.toml')

  Step 'Подготовка коммита'
  Invoke-Checked git @('add', '-A')
  Invoke-Checked git @('diff', '--cached', '--check')
  Invoke-Checked git @('diff', '--cached', '--stat')
  $confirm = Read-Host "Будет создан коммит 'Release ABN Solution $tag', отправлен в migration, затем создан тег $tag. Продолжить? (да/нет)"
  if ($confirm -notin @('да', 'ДА', 'Да', 'y', 'Y', 'yes', 'YES')) { throw 'Публикация отменена. Подготовленные изменения оставлены в рабочей копии.' }

  Step 'Коммит и отправка в migration'
  Invoke-Checked git @('commit', '-m', "Release ABN Solution $tag")
  Invoke-Checked git @('push', 'origin', 'migration')
  $commit = (& git rev-parse HEAD).Trim()
  if ($LASTEXITCODE -ne 0) { throw 'Не удалось получить SHA коммита.' }

  Step "Создание и отправка тега $tag"
  Invoke-Checked git @('tag', '-a', $tag, '-m', "ABN Solution $tag")
  Invoke-Checked git @('push', 'origin', $tag)

  Step 'Ожидание сборки и публикации GitHub Release'
  $releaseRun = Get-WorkflowRunId 'release-windows.yml' $commit
  Invoke-Checked gh @('run', 'watch', $releaseRun, '--exit-status')
  Invoke-Checked gh @('release', 'view', $tag, '--json', 'url,name,isDraft')

  Write-Host "`nРелиз $tag успешно опубликован." -ForegroundColor Green
  exit 0
} catch {
  Write-Host "`nОСТАНОВЛЕНО: $($_.Exception.Message)" -ForegroundColor Red
  Write-Host 'Проверьте git status и GitHub Actions. Если тег уже отправлен, не создавайте его повторно.' -ForegroundColor Yellow
  exit 1
}
