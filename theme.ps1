param([string]$Executable = "./QuenduDock.exe")
$ErrorActionPreference='Stop'
Add-Type @'
using System;
using System.Runtime.InteropServices;
public class Theme {
[DllImport("kernel32",CharSet=CharSet.Unicode)] public static extern IntPtr BeginUpdateResource(string f,bool b);
[DllImport("kernel32",CharSet=CharSet.Unicode)] public static extern bool UpdateResource(IntPtr h,IntPtr t,IntPtr n,ushort lang,byte[] buf,uint len);
[DllImport("kernel32",CharSet=CharSet.Unicode)] public static extern bool EndUpdateResource(IntPtr h,bool discard);
}
'@
$manifest=@'
<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
<assemblyIdentity name="QuenduDock.Native" version="2.10.0.0" type="win32" processorArchitecture="amd64"/>
<dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency>
<trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges><requestedExecutionLevel level="asInvoker" uiAccess="false"/></requestedPrivileges></security></trustInfo>
</assembly>
'@
$b=[Text.Encoding]::UTF8.GetBytes($manifest)
$h=[Theme]::BeginUpdateResource((Resolve-Path -LiteralPath $Executable).Path,$false)
$mem=[IO.MemoryStream]::new()
$writer=[IO.BinaryWriter]::new($mem)
$sizes=16,20,24,32,40,48,64,128,256
$writer.Write([uint16]0);$writer.Write([uint16]1);$writer.Write([uint16]$sizes.Count)
$i=0
foreach($n in $sizes){
 $i++
 $data=[IO.File]::ReadAllBytes((Resolve-Path "$PSScriptRoot/assets/badge$n.png").Path)
 if(![Theme]::UpdateResource($h,3,$i,0,$data,$data.Length)){throw 'Icon error'}
 $writer.Write([byte]($n%256));$writer.Write([byte]($n%256));$writer.Write([uint16]0);$writer.Write([uint16]1);$writer.Write([uint16]32);$writer.Write([uint32]$data.Length);$writer.Write([uint16]$i)
}
$g=$mem.ToArray()
if(![Theme]::UpdateResource($h,14,1,0,$g,$g.Length)){throw 'Group error'}

if(!$h -or ![Theme]::UpdateResource($h,24,1,0,$b,$b.Length) -or ![Theme]::EndUpdateResource($h,$false)){throw 'Theme failed'}
