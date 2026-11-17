#Requires -Version 7.2
param(
 [Parameter(Mandatory)][string]$BinaryDirectory,
 [Parameter(Mandatory)][string]$KernelDirectory,
 [Parameter(Mandatory)][string]$OutputDirectory,
 [Parameter(Mandatory)][string]$TemporaryDirectory,
 [ValidateSet('doc','table','show')][string[]]$Applications=@('table','show'),
 [string]$CorpusManifest,
 [string]$Python='python',
 [switch]$OverwriteCancelButton,
 [switch]$OverwriteCaptionClose,
 [switch]$SeparatedOverwrite,
 [switch]$RetryOverwrite
)
$ErrorActionPreference='Stop'
if($RetryOverwrite -and -not $SeparatedOverwrite){throw 'Retry overwrite requires separated overwrite'}
if($OverwriteCancelButton -and $OverwriteCaptionClose){throw 'Choose one overwrite dismissal route'}
if($CorpusManifest -and ($OverwriteCancelButton -or $OverwriteCaptionClose)){throw 'Overwrite dismissal routes require the standard save trial'}
if($SeparatedOverwrite -and ($CorpusManifest -or $OverwriteCancelButton -or $OverwriteCaptionClose -or
   $Applications.Count -ne 1 -or $Applications[0] -ne 'doc')){throw 'Separated overwrite requires the Doc save trial'}
$PSNativeCommandUseErrorActionPreference=$false
if(-not $IsWindows){throw 'Windows is required'}
foreach($name in @('BinaryDirectory','KernelDirectory','OutputDirectory','TemporaryDirectory')){
 Set-Variable -Name $name -Value (Resolve-Path -LiteralPath (Get-Variable -Name $name -ValueOnly)).ProviderPath
 if(-not (Test-Path -LiteralPath (Get-Variable -Name $name -ValueOnly) -PathType Container)){throw "Not a directory: $name"}
}
$worker=Join-Path $BinaryDirectory 'ely-lok-worker.exe'
if(-not (Test-Path -LiteralPath $worker -PathType Leaf)){throw 'Worker is missing'}
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -Path "$PSScriptRoot/windows-native-ui.cs"
Add-Type -Path "$PSScriptRoot/windows-trial-job.cs"
. "$PSScriptRoot/windows-native-office-content.ps1"
. "$PSScriptRoot/windows-native-office-actions.ps1"
. "$PSScriptRoot/windows-native-log.ps1"
$repo=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$compare="$PSScriptRoot/windows-office-corpus.py"
if($CorpusManifest){
 $CorpusManifest=(Resolve-Path -LiteralPath $CorpusManifest).ProviderPath
 $verified=& $Python -B $compare verify $CorpusManifest
 if($LASTEXITCODE -ne 0){throw 'Corpus preflight rejected the manifest'}
 $runs=@(($verified -join [Environment]::NewLine)|ConvertFrom-Json)
 Write-Output "Preflight passed for $($runs.Count) samples."
}else{
 $runs=@($Applications|Select-Object -Unique|ForEach-Object {
  $ext=@{doc='docx';table='xlsx';show='pptx'}[$_]
  @{id="ely-$_";path=(Join-Path $repo "packaging/windows/new/new.$ext")}
 })
}
$suite=Join-Path $OutputDirectory ('native-offices-'+[guid]::NewGuid().ToString('N').Substring(0,8))
New-Item -ItemType Directory -Path $suite | Out-Null
$records=@()
$job=$null
$app=$null
$handle=[IntPtr]0
$second='Cancel keeps this draft 中文'

function Log-Text {
 return Read-ElyNativeLog $script:log
}
function Count-Log([string]$Pattern) { return [regex]::Matches((Log-Text),$Pattern).Count }
function Wait-Until([scriptblock]$Check,[int]$Seconds=25) {
 $deadline=[DateTime]::UtcNow.AddSeconds($Seconds)
 while([DateTime]::UtcNow -lt $deadline){
  if(&$Check){return}
  if($app.HasExited){
   $result["${phase}_exit_code"]=$app.ExitCode
   throw "App exited at $($result.stage) with exit code $($app.ExitCode)"
  }
  Start-Sleep -Milliseconds 100
 }
 throw "Timed out at $($result.stage)"
}
function Capture([string]$Name,[IntPtr]$Window=$handle) {
 $rect=[ElyNativeUI]::PhysicalBounds($Window)
 $bitmap=[Drawing.Bitmap]::new($rect.R-$rect.L,$rect.B-$rect.T)
 $graphics=[Drawing.Graphics]::FromImage($bitmap)
 try{
  $dc=$graphics.GetHdc()
  try{$ok=[ElyNativeUI]::PrintWindow($Window,$dc,2)}finally{$graphics.ReleaseHdc($dc)}
  if(-not $ok){throw 'Owned window capture failed'}
  $bitmap.Save((Join-Path $case "$Name.png"))
 }finally{$graphics.Dispose();$bitmap.Dispose()}
}
function Check-Content([string]$Path,[bool]$AfterCancel,[bool]$OpenDocument=$false) {
 Assert-ElyOfficeContent $Path $application $marker $second $AfterCancel $OpenDocument
}
function Start-App([string]$InputFile,[string]$Profile,[string]$Phase) {
 $script:phase=$Phase
 $script:log=Join-Path $Profile "$slug/ely.log"
 $info=[Diagnostics.ProcessStartInfo]::new($binary)
 $info.UseShellExecute=$false
 $info.CreateNoWindow=$true
 $info.ArgumentList.Add($InputFile)
 $info.Environment['ELY_DATA_DIR']=$Profile
 $info.Environment['ELY_LOK_DIR']=$KernelDirectory
 $info.Environment['ELY_LOK_WORKER']=$worker
 $info.Environment['ELY_SMOKE']='hold'
 $info.Environment['ELY_NO_DIALOG']='1'
 $info.Environment['ELY_LOCALE']='en'
 $info.Environment['TEMP']=$TemporaryDirectory
 $info.Environment['TMP']=$TemporaryDirectory
 $script:job=[ElyTrialJob]::Start($info)
 $script:app=$job.Root
 $script:handle=[IntPtr]0
 Wait-Until {$app.Refresh();$script:handle=$app.MainWindowHandle;$handle -ne [IntPtr]0 -and (Test-ElyOpenedInput (Log-Text) $InputFile)} 45
 $result["${Phase}_opened_input"]=[IO.Path]::GetFileName($InputFile)
 $result["${Phase}_pid"]=$app.Id
 $dpi=[ElyNativeUI]::GetDpiForWindow($handle)
 if($dpi -ne 168){throw 'This coordinate-based trial supports only the validated 168 DPI layout'}
 $result.window_dpi=$dpi
 $result.window_geometry=[ElyNativeUI]::Geometry($handle)
 [ElyNativeUI]::Frame($handle)
}
function Finish-App {
 [ElyNativeUI]::Close($handle)
 if(-not $app.WaitForExit(15000)){throw 'Owned app did not close normally'}
 $result["${phase}_exit_code"]=$app.ExitCode
 if($app.ExitCode -ne 0){throw 'Owned app exited with an error'}
 $deadline=[DateTime]::UtcNow.AddSeconds(2)
 while($job.Active -gt 0 -and [DateTime]::UtcNow -lt $deadline){Start-Sleep -Milliseconds 100}
 if($job.Active -gt 0){
  $remaining=@($job.ProcessIds)
  $result["${phase}_remaining_pids"]=$remaining
  if($remaining.Count){
   $result["${phase}_remaining_processes"]=@(Get-Process -Id $remaining -ErrorAction SilentlyContinue | Select-Object Id,ProcessName)
  }
  throw 'Owned app left descendant processes'
 }
 $result["${phase}_job_empty"]=$true
 if(-not [Threading.Tasks.Task]::WaitAll([Threading.Tasks.Task[]]@($job.Stdout,$job.Stderr),5000)){throw 'Owned output did not close'}
 $job.Stdout.GetAwaiter().GetResult() | Set-Content -LiteralPath "$case/$phase-stdout.log" -Encoding utf8
 $job.Stderr.GetAwaiter().GetResult() | Set-Content -LiteralPath "$case/$phase-stderr.log" -Encoding utf8
 $job.Dispose()
 $script:job=$null
 $script:app=$null
}
function Reopen-Saved([string]$Path,[string]$Phase,[bool]$OpenDocument) {
 $savedHash=(Get-FileHash -LiteralPath $Path).Hash
 $result.stage=$Phase
 Start-App $Path "$case/$Phase-profile" $Phase
 Capture $Phase
 Finish-App
 if(-not $CorpusManifest){Check-Content $Path $true $OpenDocument}
 if((Get-FileHash -LiteralPath $Path).Hash -ne $savedHash){throw 'Reopen rewrote the file'}
}
function Wait-RetryPicker([string]$Name) {
 $script:panel=[IntPtr]0
 Wait-Until {
  if((Count-Log 'save panel was cancelled') -gt $cancelled){throw 'Expected Save As to reopen after No, but the request ended'}
  $script:panel=[ElyNativeUI]::Dialog([uint32]$app.Id,1001,'Edit')
  $panel -ne [IntPtr]::Zero -and [ElyNativeUI]::IsWindowVisible($panel)
 }
 $suggestion=[ElyNativeUI]::ReadText([ElyNativeUI]::Child($panel,1001,'Edit'))
 # The Shell can hide the known default extension in the edit field.
 if($suggestion -cne $Name -and $suggestion -cne [IO.Path]::GetFileNameWithoutExtension($Name)){
  throw "Retry picker suggested '$suggestion', expected '$Name'"
 }
}
function Wait-RetryConfirmation([string]$Target) {
 Wait-Until {
  $script:confirm=[ElyNativeUI]::Confirmation([uint32]$app.Id)
  $confirm -ne [IntPtr]::Zero -and [ElyNativeUI]::IsWindowVisible($confirm)
 }
 if([ElyNativeUI]::IsWindow($panel)){throw 'Retry picker stayed open during confirmation'}
 if(-not [ElyNativeUI]::HasDialogText($confirm,$Target)){throw 'Confirmation did not show the selected path'}
}
function Submit-RetryName([string]$Name) {
 [ElyNativeUI]::Text([ElyNativeUI]::Child($panel,1001,'Edit'),$Name)
 [ElyNativeUI]::Command($panel,1)
}
function Invoke-OverwriteRetry {
 $result.stage='reopen-picker-after-no'
 $name=[IO.Path]::GetFileName($guard)
 Wait-RetryPicker $name
 # Submitting the prefilled leaf must resolve to the same non-default directory.
 [ElyNativeUI]::Command($panel,1)
 Wait-RetryConfirmation $guard
 [ElyNativeUI]::Command($confirm,7)
 Wait-RetryPicker $name
 [ElyNativeUI]::Command($panel,2)
 Wait-Until {(Count-Log 'save panel was cancelled') -gt $cancelled}
 if((Get-FileHash -LiteralPath $guard).Hash -ne $guardHash -or
    @(Get-ChildItem -LiteralPath $guardDirectory -Force).Count -ne 1){throw 'Cancel changed the protected directory'}
 $result.prefill_and_cancel_preserved_target=$true

 $result.stage='recheck-existing-and-new'
 $otherGuard=Join-Path $guardDirectory "another.$extension"
 Copy-Item -LiteralPath $guard -Destination $otherGuard
 $cancelled=Count-Log 'save panel was cancelled'
 File-Menu
 Save-Panel $guard -Keep
 Wait-RetryConfirmation $guard
 [ElyNativeUI]::Command($confirm,7)
 Wait-RetryPicker $name
 Submit-RetryName ([IO.Path]::GetFileName($otherGuard))
 Wait-RetryConfirmation $otherGuard
 $result.second_existing_file_confirmed=$true
 [ElyNativeUI]::Command($confirm,7)
 Wait-RetryPicker ([IO.Path]::GetFileName($otherGuard))
 $before=Count-Log 'office: saved '
 Submit-RetryName 'retry-new'
 $new=Join-Path $guardDirectory "retry-new.$extension"
 Wait-Until {
  if([ElyNativeUI]::Confirmation([uint32]$app.Id) -ne [IntPtr]::Zero){throw 'New retry target unexpectedly requires confirmation'}
  (Count-Log 'office: saved ') -gt $before -and (Test-Path -LiteralPath $new -PathType Leaf)
 }
 Check-Content $new $true
 $result.new_name_saved_with_default_extension=$true

 $result.stage='retry-folder-removed'
 $goneDirectory=(New-Item -ItemType Directory -Path "$case/disappears").FullName
 $gone=Join-Path $goneDirectory "missing.$extension"
 Copy-Item -LiteralPath $guard -Destination $gone
 File-Menu
 Save-Panel $gone -Keep
 Wait-RetryConfirmation $gone
 Rename-Item -LiteralPath $goneDirectory -NewName 'moved'
 [ElyNativeUI]::Command($confirm,7)
 $script:noticeButton=[IntPtr]::Zero
 Wait-Until {
  foreach($id in 1,2){
   $notice=[ElyNativeUI]::Dialog([uint32]$app.Id,$id,'Button')
   if($notice -ne [IntPtr]::Zero -and [ElyNativeUI]::IsWindowVisible($notice) -and
      [ElyNativeUI]::HasDialogText($notice,'Using the default save folder')){
    $script:noticeButton=[ElyNativeUI]::Child($notice,$id,'Button')
    return $true
   }
  }
  return $false
 }
 if(-not [ElyNativeUI]::PostMessageW($noticeButton,0xF5,[IntPtr]::Zero,[IntPtr]::Zero)){throw 'Missing-folder notice did not dismiss'}
 Wait-RetryPicker ([IO.Path]::GetFileName($gone))
 $before=Count-Log 'office: saved '
 Submit-RetryName 'fallback-new'
 $fallback=Join-Path $guardDirectory "fallback-new.$extension"
 Wait-Until {(Count-Log 'office: saved ') -gt $before -and (Test-Path -LiteralPath $fallback -PathType Leaf)}
 Check-Content $fallback $true
 $result.missing_folder_warned_and_used_default=$true

 $result.stage='close-owner-during-confirmation'
 File-Menu
 Save-Panel $guard -Keep
 Wait-RetryConfirmation $guard
 [ElyNativeUI]::Close($handle)
 $deadline=[DateTime]::UtcNow.AddSeconds(15)
 while(-not $app.HasExited -and [DateTime]::UtcNow -lt $deadline){
  if([ElyNativeUI]::Dialog([uint32]$app.Id,1001,'Edit') -ne [IntPtr]::Zero){throw 'Picker reopened after owner close'}
  Start-Sleep -Milliseconds 25
 }
 if(-not $app.HasExited -or $app.ExitCode -ne 0){throw 'Owner did not close normally during confirmation'}
 $result.owner_exit_code=$app.ExitCode
 $result.owner_closed_without_reopening=$true
 foreach($target in @($guard,$otherGuard,(Join-Path "$case/moved" ([IO.Path]::GetFileName($gone))))){
  if((Get-FileHash -LiteralPath $target).Hash -ne $guardHash){throw 'Retry changed a protected target'}
 }
 if((Get-FileHash -LiteralPath $source).Hash -ne $original){throw 'Retry changed the original document'}
 $result.original_and_protected_targets_unchanged=$true
 $deadline=[DateTime]::UtcNow.AddSeconds(10)
 while($job.Active -gt 0 -and [DateTime]::UtcNow -lt $deadline){Start-Sleep -Milliseconds 100}
 if($job.Active -gt 0){
  $result.remaining_processes=@(Get-Process -Id $job.ProcessIds -ErrorAction SilentlyContinue | Select-Object Id,ProcessName)
 }
}

function Invoke-CorpusRoundTrip {
 $saved=Join-Path $case "saved.$extension"
 $result.stage='save-copy'
 $before=Count-Log 'office: saved '
 File-Menu
 Save-Panel $saved
 Wait-Until {(Count-Log 'office: saved ') -gt $before -and (Test-Path -LiteralPath $saved -PathType Leaf)}
 Finish-App
 Reopen-Saved $saved 'reopen' $false
 foreach($phase in @('first','reopen')){
  $logText=Get-Content -LiteralPath "$case/$phase-stderr.log" -Raw
  if(-not $logText -or $logText -match '(?im)\bERROR\b|0x80070578'){
   throw "Owned corpus window reports a lifetime error in $phase"
  }
 }
 $result.roundtrip_completed=$true
 $result.stage='compare'
 $result.comparer_sha256=(Get-FileHash -LiteralPath $compare).Hash
 & $Python -B $compare compare $source $saved "$case/compare.json"
 if($LASTEXITCODE -ne 0){throw 'Independent OOXML comparison failed'}
 $result.comparison=(Get-Content -LiteralPath "$case/compare.json" -Raw | ConvertFrom-Json)
 if($result.comparison.status -notin @('match','review')){throw 'Comparison status missing'}
 $result.reopen_unchanged=$true
 $result.saved_sha256=(Get-FileHash -LiteralPath $saved).Hash
}
foreach($run in $runs){
 $seed=$run.path
 $extension=[IO.Path]::GetExtension($seed).TrimStart('.').ToLowerInvariant()
 $application=@{docx='doc';xlsx='table';pptx='show'}[$extension]
 $slug="ely-$application"
 $alternative=@{doc='odt';table='ods';show='odp'}[$application]
 $marker=if($application -eq 'doc'){'Alpha Doc 中文正文 😀'}else{'Round13 中文表格 😀'}
 $binary=Join-Path $BinaryDirectory "$slug.exe"
 if(-not (Test-Path -LiteralPath $binary -PathType Leaf)){throw "Missing application: $slug"}
 $case=Join-Path $suite $run.id
 New-Item -ItemType Directory -Path $case | Out-Null
 $source=Join-Path $case "input.$extension"
 Copy-Item -LiteralPath $seed -Destination $source
 $original=(Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash
 $result=[ordered]@{app=$slug;binary_sha256=(Get-FileHash -LiteralPath $binary).Hash;worker_sha256=(Get-FileHash -LiteralPath $worker).Hash;stage='start';completed=$false;forced_cleanup=$false;system_ime_tested=$false}
 $result.harness_sha256=(Get-FileHash -LiteralPath $PSCommandPath).Hash
 $result.reader_sha256=(Get-FileHash -LiteralPath "$PSScriptRoot/windows-native-office-content.ps1").Hash
 $result.actions_sha256=(Get-FileHash -LiteralPath "$PSScriptRoot/windows-native-office-actions.ps1").Hash
 $result.ui_helper_sha256=(Get-FileHash -LiteralPath "$PSScriptRoot/windows-native-ui.cs").Hash
 $result.job_helper_sha256=(Get-FileHash -LiteralPath "$PSScriptRoot/windows-trial-job.cs").Hash
 try{
  if($CorpusManifest -and $original -ne $run.sha256){throw 'Copied sample differs from manifest'}
  Start-App $source "$case/profile" 'first'
  Capture 'opened'
  if($CorpusManifest){
   $result.sample_id=$run.id
   $result.source_sha256=$original
   Invoke-CorpusRoundTrip
   if((Get-FileHash -LiteralPath $source).Hash -ne $original -or (Get-FileHash -LiteralPath $seed).Hash -ne $original){
    throw 'Source or test input changed during the round trip'
   }
   $result.original_unchanged=$true
   $result.completed=$true
   continue
  }
  $result.stage='edit'
  switch($application){
   doc { Write-DocParagraph $marker }
   table { Write-Cell 'A1' $marker; Write-Cell 'B1' '=1+2' }
   show { Add-Slide }
  }
  $result.stage='default-save-as'
  $before=Count-Log 'office: saved '
  File-Menu
  $target=Join-Path $case '中文 no-extension'
  Save-Panel $target
  Wait-Until {(Count-Log 'office: saved ') -gt $before}
  $saved="$target.$extension"
  if((Test-Path -LiteralPath $target) -or -not (Test-Path -LiteralPath $saved)){throw 'Default extension differs'}
  Check-Content $saved $false
  $result.default_extension_and_contents=$true
  $result.stage='cancel-preserves-draft'
  switch($application){
   doc { Write-DocParagraph $second -Append }
   table { Write-Cell 'A2' $second }
   show { Add-Slide }
  }
  File-Menu
  $cancel=Join-Path $case 'cancelled'
  Save-Panel $cancel -Cancel
  Wait-Until {(Log-Text) -match 'save panel was cancelled'}
  if((Test-Path -LiteralPath $cancel) -or (Test-Path -LiteralPath "$cancel.$extension")){throw 'Cancel created a target'}
  $before=Count-Log 'office: saved '
  File-Menu $false
  Wait-Until {(Count-Log 'office: saved ') -gt $before}
  Check-Content $saved $true
  $result.cancel_then_ordinary_save_keeps_edits=$true
  $result.stage='decline-overwrite'
  $cancelled=Count-Log 'save panel was cancelled'
  $guardDirectory=if($SeparatedOverwrite){(New-Item -ItemType Directory -Path "$case/protected").FullName}else{$case}
  $guard=Join-Path $guardDirectory "guard.$extension"
  Copy-Item -LiteralPath $seed -Destination $guard
  $guardHash=(Get-FileHash -LiteralPath $guard).Hash
  File-Menu
  $result.decline_overwrite_step='open-save-panel'
  Save-Panel (Join-Path $guardDirectory 'guard') -Keep
  $script:confirm=[IntPtr]0
  $result.decline_overwrite_step='wait-for-confirmation'
  Wait-Until {$script:confirm=[ElyNativeUI]::Confirmation([uint32]$app.Id);$confirm -ne [IntPtr]0}
  Wait-Until {[ElyNativeUI]::IsWindowVisible($confirm)}
  if($SeparatedOverwrite){
   $result.picker_closed_before_confirmation=-not [ElyNativeUI]::IsWindow($panel)
   if(!$result.picker_closed_before_confirmation){throw 'Expected the Save As picker to close before overwrite confirmation'}
   $default=[ElyNativeUI]::SendMessageW($confirm,0x400,[IntPtr]::Zero,[IntPtr]::Zero).ToInt64()
   if($default -ne 0x534b0007){throw 'Overwrite confirmation must default to No'}
   $result.overwrite_default_no=$true
  }
  $result.decline_overwrite_step='capture-confirmation'
  Capture 'overwrite-confirmation' $confirm
  $result.decline_overwrite_step='click-no'
  [void][ElyNativeUI]::SendMessageW([ElyNativeUI]::NoButton($confirm),0xF5,[IntPtr]0,[IntPtr]0)
  $result.decline_overwrite_step='wait-for-confirmation-close'
  Wait-Until {-not [ElyNativeUI]::IsWindow($confirm)}
  if($RetryOverwrite){
   Invoke-OverwriteRetry
   $result.completed=$true
   continue
  }
  $result.overwrite_cancel_panel_enabled=[ElyNativeUI]::IsWindowEnabled($panel)
  if($SeparatedOverwrite){
   $result.decline_overwrite_step='cancel-reopened-picker'
   Wait-RetryPicker ([IO.Path]::GetFileName($guard))
   [ElyNativeUI]::Command($panel,2)
  }elseif($OverwriteCancelButton){
   $result.decline_overwrite_step='wait-for-cancel-button'
   $script:cancelButton=[IntPtr]0
   Wait-Until {
    $script:cancelButton=[ElyNativeUI]::Child($panel,2,'Button')
    [ElyNativeUI]::IsWindowEnabled($panel) -and $cancelButton -ne [IntPtr]0 -and
      [ElyNativeUI]::IsWindowVisible($cancelButton) -and [ElyNativeUI]::IsWindowEnabled($cancelButton)
   }
   $result.decline_overwrite_step='click-cancel-button'
   if(-not [ElyNativeUI]::PostMessageW($cancelButton,0xF5,[IntPtr]0,[IntPtr]0)){throw 'Owned cancel button refused'}
  }elseif($OverwriteCaptionClose){
   $result.decline_overwrite_step='wait-for-caption-close'
   Wait-Until {[ElyNativeUI]::IsWindowVisible($panel) -and [ElyNativeUI]::IsWindowEnabled($panel)}
   $result.decline_overwrite_step='caption-close-command'
   [ElyNativeUI]::CaptionClose($panel)
  }else{
   $result.decline_overwrite_step='cancel-save-panel'
   [ElyNativeUI]::Close($panel)
  }
  Wait-Until {-not [ElyNativeUI]::IsWindow($panel) -and (Count-Log 'save panel was cancelled') -gt $cancelled}
  if((Get-FileHash -LiteralPath $guard).Hash -ne $guardHash){throw 'Declined overwrite changed the target'}
  $result.decline_overwrite_step='target-verified'
  $result.declined_overwrite_preserves_target=$true
  if($SeparatedOverwrite){
   $files=@(Get-ChildItem -LiteralPath $guardDirectory -Force)
   if($files.Count -ne 1 -or $files[0].FullName -ne $guard){throw 'Refusal left files in the target directory'}
   $result.refusal_leaves_no_temporary_files=$true
   $result.stage='cancel-overwrite-confirmation'
   $cancelled=Count-Log 'save panel was cancelled'
   File-Menu
   Save-Panel $guard -Keep
   Wait-Until {$script:confirm=[ElyNativeUI]::Confirmation([uint32]$app.Id);$confirm -ne [IntPtr]0 -and [ElyNativeUI]::IsWindowVisible($confirm)}
   if([ElyNativeUI]::IsWindow($panel)){throw 'Save As picker stayed open during confirmation cancellation'}
   [ElyNativeUI]::Command($confirm,2)
   Wait-Until {-not [ElyNativeUI]::IsWindow($confirm) -and (Count-Log 'save panel was cancelled') -gt $cancelled}
   $files=@(Get-ChildItem -LiteralPath $guardDirectory -Force)
   if($files.Count -ne 1 -or (Get-FileHash -LiteralPath $guard).Hash -ne $guardHash){throw 'Confirmation cancellation changed the protected directory'}
   $result.cancel_confirmation_preserves_target=$true
   $result.stage='approve-overwrite'
   $approved=Join-Path $guardDirectory "approved.$extension"
   Copy-Item -LiteralPath $seed -Destination $approved
   $before=Count-Log 'office: saved '
   File-Menu
   Save-Panel $approved -Keep
   Wait-Until {$script:confirm=[ElyNativeUI]::Confirmation([uint32]$app.Id);$confirm -ne [IntPtr]0 -and [ElyNativeUI]::IsWindowVisible($confirm)}
   if([ElyNativeUI]::IsWindow($panel)){throw 'Save As picker stayed open during approval'}
   $yes=[ElyNativeUI]::Child($confirm,6,'Button')
   if($yes -eq [IntPtr]::Zero -or ![ElyNativeUI]::PostMessageW($yes,0xF5,[IntPtr]::Zero,[IntPtr]::Zero)){throw 'Owned Yes button refused'}
   Wait-Until {(Count-Log 'office: saved ') -gt $before}
   Check-Content $approved $true
   $result.approved_overwrite_saved_expected_contents=$true
  }
  $result.stage='explicit-open-document'
  $before=Count-Log 'office: saved '
  File-Menu
  $other=Join-Path $case "explicit.$alternative"
  Save-Panel $other
  Wait-Until {(Count-Log 'office: saved ') -gt $before}
  if(Test-Path -LiteralPath "$other.$extension"){throw 'Explicit format gained an unwanted suffix'}
  Check-Content $other $true $true
  $result.explicit_format_contents=$true
  Capture 'saved'
  $result.stage='close'
  Finish-App
  if((Get-FileHash -LiteralPath $source).Hash -ne $original){throw 'Save As changed the original input'}
  $result.original_unchanged=$true
  if($application -eq 'doc'){
   Reopen-Saved $saved 'reopen-docx' $false
   $result.docx_reopen_unchanged=$true
  }
  Reopen-Saved $other 'reopen' $true
  $result.reopen_unchanged=$true
  $result.completed=$true
 }catch{
  $result.error=$_.Exception.Message
  if($app -and -not $app.HasExited){[ElyNativeUI]::Dump([uint32]$app.Id)|Set-Content -LiteralPath "$case/owned-windows.txt";try{Capture 'failure'}catch{}}
 }finally{
  if($job){
   if($job.Active -gt 0){$job.Stop();$result.forced_cleanup=$true}
   if([Threading.Tasks.Task]::WaitAll([Threading.Tasks.Task[]]@($job.Stdout,$job.Stderr),5000)){
    $job.Stdout.GetAwaiter().GetResult()|Set-Content -LiteralPath "$case/$phase-stdout.log" -Encoding utf8
    $job.Stderr.GetAwaiter().GetResult()|Set-Content -LiteralPath "$case/$phase-stderr.log" -Encoding utf8
   }
   $job.Dispose();$job=$null;$app=$null
  }
  $records+=@{suite=$case;result=$result}
  $records|ConvertTo-Json -Depth 9|Set-Content -LiteralPath "$suite/results.json" -Encoding utf8
 }
}
Write-Output "$suite/results.json"
if(@($records|Where-Object {-not $_.result.completed -or $_.result.forced_cleanup}).Count){exit 1}
if($CorpusManifest -and @($records|Where-Object {$_.result.comparison.status -eq 'review'}).Count){exit 2}
