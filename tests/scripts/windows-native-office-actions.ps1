function Key([int]$Code) {
 [ElyNativeUI]::Key($handle,[uint32]$Code)
}
function Type-Text([string]$Text) {
 foreach($character in $Text.ToCharArray()){
  if(-not [ElyNativeUI]::PostMessageW($handle,0x102,[IntPtr][int]$character,[IntPtr]0)){throw 'Owned character post failed'}
 }
}
function Write-DocParagraph([string]$Text,[switch]$Append) {
 if($Append){
  Key 35
  Key 13
 }else{
  [ElyNativeUI]::Click($handle,580,330)
 }
 Type-Text $Text
 [ElyNativeUI]::Frame($handle)
}
function Clear-Field {
 Key 35
 for($index=0;$index -lt 40;$index++){Key 8}
}
function Write-Cell([string]$Address,[string]$Text) {
 $before=Count-Log 'ran cell.goto'
 [ElyNativeUI]::Click($handle,80,193)
 [ElyNativeUI]::Frame($handle)
 Clear-Field
 Type-Text $Address
 Key 13
 Wait-Until {(Count-Log 'ran cell.goto') -gt $before}
 [ElyNativeUI]::Frame($handle)
 $before=Count-Log 'ran cell.enter'
 [ElyNativeUI]::Click($handle,400,193)
 [ElyNativeUI]::Frame($handle)
 Clear-Field
 Type-Text $Text
 Key 13
 Wait-Until {(Count-Log 'ran cell.enter') -gt $before}
 [ElyNativeUI]::Frame($handle)
}
function Add-Slide {
 $before=Count-Log 'ran slide.insert'
 [ElyNativeUI]::Click($handle,232,87)
 [ElyNativeUI]::Frame($handle)
 [ElyNativeUI]::Click($handle,263,146)
 Wait-Until {(Count-Log 'ran slide.insert') -gt $before}
 [ElyNativeUI]::Frame($handle)
}
function File-Menu([bool]$SaveAs=$true) {
 [ElyNativeUI]::Click($handle,163,87)
 [ElyNativeUI]::Frame($handle)
 $y=if($SaveAs){293}else{244}
 [ElyNativeUI]::QueueClick($handle,205,$y)
}
function Save-Panel([string]$Path,[switch]$Cancel,[switch]$Keep,[Collections.IDictionary]$Record=$result) {
 $script:panel=[IntPtr]0
 Wait-Until {
  $script:panel=[ElyNativeUI]::Dialog([uint32]$app.Id,1001,'Edit')
  $panel -ne [IntPtr]0 -and [ElyNativeUI]::IsWindowVisible($panel)
 }
 $edit=[ElyNativeUI]::Child($panel,1001,'Edit')
 $suggested=[ElyNativeUI]::ReadText($edit)
 $expected=[IO.Path]::GetFullPath($Path)
 [ElyNativeUI]::Text($edit,$expected)
 $submission=[ordered]@{stage=$Record.stage;expected=$expected;suggested=$suggested;observed=[ElyNativeUI]::ReadText($edit)}
 $Record.save_dialogs=@($Record.save_dialogs | Where-Object {$_})+@($submission)
 if($submission.observed -cne $expected){throw 'Owned Save As filename differs before submission'}
 if($Cancel){[ElyNativeUI]::Close($panel)}else{[ElyNativeUI]::Command($panel,1)}
 if(-not $Keep){
  Wait-Until {
   $confirm=[ElyNativeUI]::Confirmation([uint32]$app.Id)
   if($confirm -ne [IntPtr]0){
    $submission.confirmation=[ElyNativeUI]::Title($confirm)
    $submission.after_submit=[ElyNativeUI]::ReadText($edit)
    Capture 'unexpected-confirmation' $confirm
    throw 'Unexpected overwrite confirmation in owned Save As'
   }
   -not [ElyNativeUI]::IsWindow($panel)
  }
 }
}
