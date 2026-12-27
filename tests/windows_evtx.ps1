$ErrorActionPreference = 'Stop'
$provider = 'DFIRExplorerTest' + [Guid]::NewGuid().ToString('N')
$fixture = Join-Path $env:RUNNER_TEMP 'dfir-synthetic-application.evtx'
$oracle = Join-Path $env:RUNNER_TEMP 'dfir-synthetic-application.json'

foreach ($id in 101, 102) {
    eventcreate /L APPLICATION /T INFORMATION /SO $provider /ID $id /D "DFIR Log Explorer synthetic EVTX $id"
    if ($LASTEXITCODE -ne 0) { throw "Cannot create synthetic Windows event $id." }
}

wevtutil epl Application $fixture "/q:*[System[Provider[@Name='$provider']]]"
if ($LASTEXITCODE -ne 0) { throw 'Cannot export the synthetic Windows events.' }

$events = @(Get-WinEvent -Path $fixture -Oldest | ForEach-Object {
    $xml = [xml]$_.ToXml()
    @{
        xmlRecordId = [string]$xml.Event.System.EventRecordID
        eventId = $_.Id
        provider = $_.ProviderName
        channel = $_.LogName
        computer = $_.MachineName
        timestampMs = ([DateTimeOffset]$_.TimeCreated).ToUnixTimeMilliseconds()
    }
})
if ($events.Count -ne 2) { throw "Expected two synthetic events, found $($events.Count)." }
ConvertTo-Json -InputObject $events -Compress | Set-Content -Path $oracle -Encoding utf8NoBOM

$env:DFIR_EVTX_ORACLE_FILE = $fixture
$env:DFIR_EVTX_ORACLE_JSON = $oracle
cargo test --workspace --release --locked --target x86_64-pc-windows-msvc windows_export_matches_windows_event_log -- --ignored
if ($LASTEXITCODE -ne 0) { throw 'EVTX import differs from Windows Event Log.' }
