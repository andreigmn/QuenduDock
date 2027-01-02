$ErrorActionPreference='Stop'
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class TestWindow {
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr w,int show);
 [DllImport("user32.dll")] public static extern IntPtr GetDlgItem(IntPtr w,int id);
 public delegate bool EnumProc(IntPtr w,IntPtr l);
 [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc f, IntPtr l);
 [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w,out uint pid);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr w,StringBuilder s,int n);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr w,StringBuilder s,int n);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w,uint m,IntPtr a,IntPtr b);
 public static IntPtr Find(int id,string cls) {
  IntPtr result=IntPtr.Zero;
  EnumWindows((w,l)=>{uint p;GetWindowThreadProcessId(w,out p);
   if(p==id){var s=new StringBuilder(512);GetClassName(w,s,512);
    if(s.ToString()==cls){GetWindowText(w,s,512);if(s.ToString().StartsWith("QuenduDock")){result=w;return false;}}}
   return true;},IntPtr.Zero);
  return result;
 }
}
"@
$env:LOCALAPPDATA=Join-Path ([IO.Path]::GetTempPath()) ("test-profile-"+[guid]::NewGuid())
$profileDir=Join-Path $env:LOCALAPPDATA QuenduDock
New-Item -ItemType Directory $profileDir | Out-Null
New-Item -ItemType File "$profileDir/disable-auto-update" | Out-Null
function Wait-ForTestWindow($cls) {
 for($i=0;$i -lt 100;$i++){
  if($proc.HasExited){throw "Early exit $cls"}
  $w=[TestWindow]::Find($proc.Id,$cls)
  if($w -ne 0){return $w}
  Start-Sleep -Milliseconds 100
 }
 throw "Missing $cls"
}
foreach($action in 'close','escape','enter','decline','accept','relaunch'){
 $proc=Start-Process -FilePath (Resolve-Path ./QuenduDock.exe) -WindowStyle Hidden -PassThru
 try {
  if($action -ne 'relaunch'){
   $box=Wait-ForTestWindow 'QuenduDockAgreement'
   [void][TestWindow]::ShowWindow($box,4)
   if([TestWindow]::Find($proc.Id,'QuenduDockNative') -ne 0){throw 'Workspace before consent'}
   switch($action){
    'close'   {[void][TestWindow]::PostMessage($box,16,0,0)}
    'escape'  {[void][TestWindow]::PostMessage($box,256,27,0)}
    'enter'   {[void][TestWindow]::PostMessage($box,256,13,0)}
    default {
     $id=if($action -eq 'accept'){102}else{101}
     $button=[TestWindow]::GetDlgItem($box,$id)
     if(!$button){throw 'Missing button'}
     [void][TestWindow]::PostMessage($button,245,0,0)
    }
   }
  }
  $accepted=$action -in 'accept','relaunch'
  if($accepted){
   $main=Wait-ForTestWindow 'QuenduDockNative'
   if((Get-Content "$profileDir/responsible-use.txt" -Raw) -ne 'agreed-v1'){throw 'Not saved'}
   [void][TestWindow]::PostMessage($main,16,0,0)
  }
  if(!$proc.WaitForExit(9000)){throw "Timeout $action"}
  if(!$accepted -and (Test-Path "$profileDir/responsible-use.txt")){throw 'Unexpected agreement'}
  if($proc.ExitCode -ne 0){throw "Exit $($proc.ExitCode)"}
  Write-Output "PASS $action"
 }finally{if(!$proc.HasExited){$proc.Kill()}}
}
