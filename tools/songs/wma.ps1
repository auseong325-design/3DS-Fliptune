# Real files of the encoders in Windows. Run from Git Bash by tools/songs/windows.sh
# With a .wav as -dst it is the other way round: what the decoders in Windows make of -src (whose -rate and -ch are wanted).
param($src,$dst,$sub,$rate,$ch,$bits,$bps)
Add-Type -AssemblyName System.Runtime.WindowsRuntime
[void][Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime]
[void][Windows.Media.Transcoding.MediaTranscoder,Windows.Media.Transcoding,ContentType=WindowsRuntime]
[void][Windows.Media.MediaProperties.MediaEncodingProfile,Windows.Media.MediaProperties,ContentType=WindowsRuntime]
$m=[System.WindowsRuntimeSystemExtensions].GetMethods()|?{$_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1}
$op=($m|?{$_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'})[0]
$ap=($m|?{$_.GetParameters()[0].ParameterType.Name -eq 'IAsyncActionWithProgress`1'})[0]
function Get-Awaited($a,$t){$k=$op.MakeGenericMethod($t).Invoke($null,@($a));$k.Wait();$k.Result}
$f=Get-Awaited ([Windows.Storage.StorageFile]::GetFileFromPathAsync($src)) ([Windows.Storage.StorageFile])
$d=Get-Awaited ([Windows.Storage.StorageFolder]::GetFolderFromPathAsync((Split-Path $dst))) ([Windows.Storage.StorageFolder])
$o=Get-Awaited ($d.CreateFileAsync((Split-Path $dst -Leaf),[Windows.Storage.CreationCollisionOption]::ReplaceExisting)) ([Windows.Storage.StorageFile])
$p=[Windows.Media.MediaProperties.MediaEncodingProfile]::CreateWma([Windows.Media.MediaProperties.AudioEncodingQuality]::High)
if($sub -and $sub -ne 'no'){$p.Audio.Subtype=$sub}
$p.Audio.SampleRate=$rate;$p.Audio.ChannelCount=$ch;$p.Audio.BitsPerSample=$bits;$p.Audio.Bitrate=$bps
if($dst -like '*.wav'){
  $p=[Windows.Media.MediaProperties.MediaEncodingProfile]::CreateWav([Windows.Media.MediaProperties.AudioEncodingQuality]::High)
  $p.Audio=[Windows.Media.MediaProperties.AudioEncodingProperties]::CreatePcm($rate,$ch,16)
}
$t=New-Object Windows.Media.Transcoding.MediaTranscoder
$r=Get-Awaited ($t.PrepareFileTranscodeAsync($f,$o,$p)) ([Windows.Media.Transcoding.PrepareTranscodeResult])
"$dst can=$($r.CanTranscode) $($r.FailureReason) $($p.Audio.Subtype)"
if($r.CanTranscode){$k=$ap.MakeGenericMethod([double]).Invoke($null,@($r.TranscodeAsync()));$k.Wait()}
