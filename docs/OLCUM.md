# Boşta bellek ve işlemci ölçümü

Bilgisayarı rahat bırakıp panelleri kapattıktan yaklaşık 30 saniye sonra ölç. Pencere açıp kapatmak ya da fareyi çubukta gezdirmek sonucu yükseltir.
İşlemci değeri **tek çekirdeğin** yüzdesidir; Görev Yöneticisi bütün çekirdeklere böldüğü için orada daha küçük görünür.

Aşağıdakini PowerShell'e yapıştır. Bir dakika sürer; süreyi değiştirmek için `$sn` değerini değiştir.

```powershell
$sn = 60
$once = @{}; Get-Process smooth | ForEach-Object { $once[$_.Id] = $_.TotalProcessorTime.TotalSeconds }
Start-Sleep $sn
Get-Process smooth | Where-Object { $once.ContainsKey($_.Id) } | ForEach-Object {
  [pscustomobject]@{
    Kimlik = $_.Id
    'Özel bellek (MB)' = [math]::Round($_.PrivateMemorySize64 / 1MB, 1)
    'Çekirdek (%)' = [math]::Round(($_.TotalProcessorTime.TotalSeconds - $once[$_.Id]) / $sn * 100, 2)
    'Ağ bağlantısı' = @(Get-NetTCPConnection -OwningProcess $_.Id -State Established -ErrorAction SilentlyContinue).Count
  }
} | Format-Table -AutoSize
```

- İki satır çıkması normal: küçük olan (yaklaşık 2 MB) bekçidir, Smooth çökerse görev çubuğunu geri getirir.
- Hedef: tek 1080p ekranda, bütün yeni özellikler açıkken özel bellek tabandan en fazla 8 MB fazla, işlemci %1'in altında.
- Bir özelliğin payını görmek için Ayarlar'dan kapat, Smooth'u yeniden başlat ve yeniden ölç. Resimli bir panel açtıysan önce 10 saniye bekle; büyük resimler panel kapandıktan 5 saniye sonra bırakılır.
- Ağ bağlantısı boşta 0 olmalı. Aeri çalarken hapta ya da ana panelde görünüyorsa 1 normaldir; Işıklar paneli açıkken köprüye de bağlantı olur.
