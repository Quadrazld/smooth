# Acil durum: Claude olmadan ne yaparım?

Claude'un kotası bitti ve son hâl GitHub'a gitmediyse panik yok: **dosyalar bilgisayarda duruyor, hiçbir şey kaybolmaz.**
Kota yenilenince Claude kaldığı yerden devam edebilir. Beklemek istemezsen aşağıdakileri sırayla yap.

Başlat'a `powershell` yaz, aç. Önce Smooth'un klasörüne gir (klasörü pencereye sürükleyince yolu kendiliğinden yazılır):

    cd "smooth klasörünün yolu"

## 1. Son hâli GitHub'a yedekle

Yayın yapmaz, kimseye güncelleme gitmez.

    git status
    git add -A
    git commit -m "Yedek"
    git push

- `git status` listesinde tanımadığın, şifre ya da kişisel bilgi olabilecek bir dosya varsa dur. **Bu depo herkese açık.**
- "nothing to commit" derse değişiklik zaten kaydedilmiştir, yalnızca `git push` yap.
- `git push` hata verirse internete bak, yeniden dene. Kaydettiğin yine bilgisayarda durur.
- Şunları **yazma**, değişiklikleri silebilir: `git reset --hard`, `git checkout .`, `git clean`, `git push --force`

## 2. Smooth bozulduysa

Görev çubuğu kaybolduysa Ctrl+Shift+Esc ile Görev Yöneticisi'ni aç, "Yeni görev çalıştır"a şunu yaz:

    %LOCALAPPDATA%\Programs\Smooth\smooth.exe --restore

Windows'un kendi çubuğu geri gelir. Çalışan son sürüme dönmek için kendi GitHub sayfandaki **Releases**'ten en üstteki `smooth.exe`'yi indir, indiği klasörde:

    .\smooth.exe --quit
    .\smooth.exe --install

Ayarların silinmez.

## 3. Bilgisayardaki son hâli kur

    cargo build --release -p smooth-shell --target-dir target/lyrics-dene3
    .\target\lyrics-dene3\release\smooth.exe --quit
    .\target\lyrics-dene3\release\smooth.exe --install

İlk satır kırmızı `error` ile biterse kod yarım kalmıştır: kurma, Claude'u bekle.

## 4. Yeni sürüm yayınla

Acil değilse Claude'u bekle. Yapacaksan önce 3. adım hatasız bitmiş ve denenmiş olsun. Örnek sürüm 1.4.7:

1. `Cargo.toml` içinde yukarıdaki `version = "..."` satırını `version = "1.4.7"` yap.
2. `CHANGELOG.md`'nin en üst başlığı `## 1.4.7` olsun, altında yenilikler yazsın.
3. 3. adımı yeniden yap (`Cargo.lock` da böyle güncellenir).
4. Sırayla:

        git add -A
        git commit -m "1.4.7"
        git push
        git push origin HEAD:main
        git tag v1.4.7
        git push origin v1.4.7

GitHub gerisini kendisi yapar, birkaç dakika sonra Releases'te görünür. **Actions** sayfasında kırmızı çarpı varsa yayınlanmamıştır, eski sürüm kalır.

## 5. İndirdiğim dosya gerçek mi?

    Get-FileHash .\smooth.exe

Çıkan kod, **aynı sayfadaki aynı sürümün** `SHA256SUMS.txt` dosyasındakiyle aynı olmalı. Büyük küçük harf fark etmez.

- Orijinal Smooth ile bu sürüm ayrı programlardır. Orijinalin sitesindeki kod bu sürümle **hiç tutmaz**, bu normaldir.
- Bilgisayarda derlenen dosyanın kodu da GitHub'dakinden farklı çıkar, bu da normaldir.
- Orijinalin `smooth.exe`'sini kurma: bu sürümün yerine geçer ve buradaki özellikler gider.

## Claude dönünce

Şunu yaz: "Devir notunu oku. Kota bitmişti, şunları yaptım: …"
