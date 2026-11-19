param([Parameter(Mandatory=$true)][string]$Executable,[Parameter(Mandatory=$true)][string]$Icon)
$ErrorActionPreference='Stop'
if(-not('StrideIconResource' -as [type])) {
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class StrideIconResource {
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)] static extern IntPtr LoadLibraryExW(string path,IntPtr reserved,uint flags);
 [DllImport("kernel32.dll",SetLastError=true)] static extern IntPtr FindResourceW(IntPtr module,IntPtr name,IntPtr type);
 [DllImport("kernel32.dll")] static extern uint SizeofResource(IntPtr module,IntPtr resource);
 [DllImport("kernel32.dll")] static extern IntPtr LoadResource(IntPtr module,IntPtr resource);
 [DllImport("kernel32.dll")] static extern IntPtr LockResource(IntPtr resource);
 [DllImport("kernel32.dll")] static extern bool FreeLibrary(IntPtr module);
 static byte[] Read(IntPtr module,int name,int type) {
   IntPtr resource=FindResourceW(module,(IntPtr)name,(IntPtr)type);
   if(resource==IntPtr.Zero)throw new Exception("Icon resource missing");
   byte[] bytes=new byte[SizeofResource(module,resource)];
   Marshal.Copy(LockResource(LoadResource(module,resource)),bytes,0,bytes.Length);return bytes;
 }
 public static byte[] IconBytes(string path) {
   IntPtr module=LoadLibraryExW(path,IntPtr.Zero,2);
   if(module==IntPtr.Zero)throw new Exception("Could not map PE resources: "+Marshal.GetLastWin32Error());
   try {byte[] group=Read(module,1,14);return Read(module,BitConverter.ToUInt16(group,18),3);}finally{FreeLibrary(module);}
 }
}
"@
}
$source=[IO.File]::ReadAllBytes([IO.Path]::GetFullPath($Icon))
$offset=[BitConverter]::ToUInt32($source,18);$length=[BitConverter]::ToUInt32($source,14)
$embedded=[StrideIconResource]::IconBytes([IO.Path]::GetFullPath($Executable))
if($embedded.Length -ne $length){throw 'Embedded icon length differs from supplied ICO frame.'}
for($i=0;$i -lt $length;$i++){if($embedded[$i] -ne $source[$offset+$i]){throw 'Embedded icon differs from supplied ICO frame.'}}
$info=[Diagnostics.FileVersionInfo]::GetVersionInfo([IO.Path]::GetFullPath($Executable))
if($info.ProductName -ne 'Stride' -or $info.FileDescription -ne 'Stride Browser'){throw 'Incorrect executable branding.'}
[pscustomobject]@{Executable=$Executable;IconFrameMatches=$true;Product=$info.ProductName;Version=$info.FileVersion;SourceHash=(Get-FileHash -LiteralPath $Icon -Algorithm SHA256).Hash;IconWidth=$source[6];IconHeight=$source[7]} | ConvertTo-Json
