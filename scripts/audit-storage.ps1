param([string]$ApplicationRoot=(Join-Path $env:LOCALAPPDATA 'Stride'),[string]$ReportPath)
$ErrorActionPreference='Stop'
# Only fixed metadata/count queries. Credential, cookie, URL and username columns are never read.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class StrideSqlAudit {
 [DllImport("winsqlite3",CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_open_v2([MarshalAs(UnmanagedType.LPUTF8Str)] string path,out IntPtr db,int flags,IntPtr vfs);
 [DllImport("winsqlite3",CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_prepare_v2(IntPtr db,[MarshalAs(UnmanagedType.LPUTF8Str)] string sql,int size,out IntPtr stmt,IntPtr tail);
 [DllImport("winsqlite3",CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_step(IntPtr stmt);
 [DllImport("winsqlite3",CallingConvention=CallingConvention.Cdecl)] static extern long sqlite3_column_int64(IntPtr stmt,int column);
 [DllImport("winsqlite3",CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_finalize(IntPtr stmt);
 [DllImport("winsqlite3",CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_close_v2(IntPtr db);
 public static long Count(string path,string kind){string sql;switch(kind){case "logins":sql="SELECT COUNT(*) FROM logins";break;case "cookies":sql="SELECT COUNT(*) FROM cookies";break;case "urls":sql="SELECT COUNT(*) FROM urls";break;case "schema":sql="SELECT COUNT(*) FROM sqlite_master WHERE type='table'";break;default:throw new ArgumentException();}
  IntPtr db,stmt=IntPtr.Zero;int code=sqlite3_open_v2(path,out db,1,IntPtr.Zero);if(code!=0){if(db!=IntPtr.Zero)sqlite3_close_v2(db);throw new Exception("Read-only database open failed ("+code+")");}try{code=sqlite3_prepare_v2(db,sql,-1,out stmt,IntPtr.Zero);if(code!=0)throw new Exception("Count query unavailable ("+code+")");code=sqlite3_step(stmt);if(code!=100)throw new Exception("Count query blocked ("+code+")");return sqlite3_column_int64(stmt,0);}finally{if(stmt!=IntPtr.Zero)sqlite3_finalize(stmt);sqlite3_close_v2(db);}}
}
'@
$root=[IO.Path]::GetFullPath($ApplicationRoot)
if(-not(Test-Path -LiteralPath $root -PathType Container)){throw 'Stride application data was not found.'}
$profile=Get-Content -LiteralPath (Join-Path $root 'profile.json') -Raw | ConvertFrom-Json
$summary=[ordered]@{root=$root;legacyVaultRecords=@($profile.passwords).Count;recordedVisits=@($profile.history).Count;bookmarks=@($profile.bookmarks).Count;onboardingFieldPresent=($null -ne $profile.PSObject.Properties['onboarding_complete']);databases=@()}
foreach($file in Get-ChildItem -LiteralPath $root -Recurse -File -ErrorAction SilentlyContinue | Where-Object {$_.Name -in @('Login Data','Cookies','History','vault.sqlite3')}){
 $relative=$file.FullName.Substring($root.Length+1);$kind=switch($file.Name){'Login Data'{'logins'}'Cookies'{'cookies'}'History'{'urls'}default{'schema'}}
 $entry=[ordered]@{path=$relative;bytes=$file.Length;tableCount=$null;recordCount=$null;error=$null}
 try{$entry.tableCount=[StrideSqlAudit]::Count($file.FullName,'schema');$entry.recordCount=[StrideSqlAudit]::Count($file.FullName,$kind)}catch{$entry.error=$_.Exception.InnerException.Message;if(-not $entry.error){$entry.error='Read-only count unavailable.'}}
 $summary.databases+=,$entry
}
$json=$summary|ConvertTo-Json -Depth 8
if($ReportPath){[IO.File]::WriteAllText([IO.Path]::GetFullPath($ReportPath),$json,[Text.UTF8Encoding]::new($false))}
$json
