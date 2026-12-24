# In the VM, C:\Games\drive\once.exe being the launcher (taken.ps1 beside it):
# `run` with no game there starts no chain of itself (it did: 650 of them,
# process_ready called twice); stopped at the fifth process.
# the program run twice (plain, and with Game.dll's address taken): how many processes of it there were at most
foreach($how in 'plain','taken'){
  $exe='C:\Games\drive\once.exe'
  if($how -eq 'plain'){ $p=Start-Process $exe -ArgumentList 'run','C:\nothing-here','-window' -PassThru -RedirectStandardError C:\Games\drive\once.err -RedirectStandardOutput C:\Games\drive\once.txt -WindowStyle Hidden }
  else { $p=Start-Process powershell -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','C:\Games\drive\taken.ps1',$exe,'6F000000','"run C:\nothing-here -window"' -PassThru -RedirectStandardError C:\Games\drive\once.err -RedirectStandardOutput C:\Games\drive\once.txt -WindowStyle Hidden }
  $ids=@{}
  foreach($i in 1..150){ Get-Process once -ErrorAction SilentlyContinue | % { $ids[$_.Id]=1 }
    if($ids.Count -gt 4){ Rename-Item $exe stopped2.exe; Get-Process once -ErrorAction SilentlyContinue | Stop-Process -Force; "RUNAWAY"; exit 1 }
    if($p.HasExited){break}; Start-Sleep -Milliseconds 100 }
  "$how`: $($ids.Count) processes in all, exited $($p.HasExited) code $($p.ExitCode)"
  Get-Content C:\Games\drive\once.txt,C:\Games\drive\once.err -Tail 3
}
