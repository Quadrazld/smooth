# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use Smooth: what they will notice, in plain words.

## 2.0.9

### Yeni

- Telefondaki kumandada "Bilgisayarım" sekmesi: ışıkları açıp kapatır, bilgisayarı uyutur ya da kapatır. Işıklar panelindeki kartların aynısını gösterir; sıran, gizlediklerin ve birleştirdiklerin orada da geçerlidir. Uyut'a ya da Kapat'a dokununca süreyi çarkla seçersin, basılı tutunca 1 dakika saymaya başlar. Sayarken yine basılı tutmak iptal eder; bilgisayardan da iptal edilir. Üçünün de ayrı izni vardır, hepsi kapalı gelir: Ayarlar > Telefon > Kumanda sayfası. Bilgisayar kilitliyken çalışmaz, uyuyan bilgisayarı da uyandırmaz.

### Farklı

- Hava durumu panelindeki canlandırma çok daha belirgin: güneşin dönen ışınları, yerde sıçrayan yağmur, daha iri kar, çakan şimşek ve kayan yıldızlar var. Yağmurun ve karın çokluğu o anki yağışa, eğimi rüzgâra göre değişir.
- Gece artık her havada gece gibidir: gökyüzü koyulaşır, bulutlar ve yağmur da gece rengini alır. Güneş battığında hava durumu henüz yenilenmemişse bile geceye geçer.

### Düzeltilen

- Hava durumunun saatlik satırı akşam karanlığında güneş göstermez; yerinin gün doğumu ve batımına bakar.

## 2.0.8

### Düzeltilen

- Senkron sürerken ışıkların yüzdesini değiştirsen de senkron kapanınca başlamadan önceki yüzdelerine dönerler. Yüzde 20'deyken başlatıp 100'e çıkardıysan yine 20 olur. Hue ve Govee için geçerli.

## 2.0.7

### Yeni

- Saatin adasına "Soru sor" eklenebilir. Saati yukarı ya da aşağı çekince gelir; yazdığın soru bu bilgisayardaki Yerel Asistan'da açılır, program kapalıysa önce o açılır. İndirmeler de saatin yerindeyse çekince üçü bir çarkta görünür. Soru internete gitmez, Smooth'ta saklanmaz. Açmak için: Ayarlar > Saat paneli > Soru sor.
- Ekranla senkronda geçiş seçilebilir: yumuşak, dengeli ya da hızlı. Hızlı, oyunlar içindir; iki çubuklu Govee'ler onda saniyede 25 renk alır. Yeri: Ayarlar > Işıklar.
- Ortak listeler: evdeki bilgisayarlar aynı eksik ve yemek listesini görür. Saati yukarı ya da aşağı çekince gelir; istersen kendi adası olur. Yazdıkların Onayla'ya basana kadar yalnızca sende durur, basınca hepsi birlikte gider. Birisi bir şey ekleyince haber verir, 20 dakikada en çok bir kez. Bilgisayarlar 6 haneli bir kodla eşleşir; bağlantı şifrelidir ve ev ağından çıkmaz. Açmak için: Ayarlar > Ortak listeler.

### Farklı

- Hue ışıkları ekranı daha düzenli ve daha az gecikmeyle izler.

### Düzeltilen

- Senkron kapanınca ışıkların parlaklık yüzdesi eski hâline dönüyor. Smooth artık ışıklara sorar, dönmeyene yeniden söyler; çubuktaki düğme de senkrondaki kısık yüzdede kalmaz.

## 2.0.6

### Yeni

- Hava durumu panelinin arkasında hava canlanır: güneş, yıldızlar, bulutlar, sis, yağmur, kar ve fırtına. Windows'ta animasyonlar kapalıysa durur.
- Hava durumunda yağış şansı da yazar.
- Takvim panelinde Kronometre, Sayaç, Odaklan, Kapat ve Uyku yan yana. Süre, telefondaki gibi saat ve dakikayı kaydırarak seçilir; tekerlek ve tıklama da çalışır.
- Bilgisayar belirli bir süre sonra uykuya da geçebilir. Kapatmada olduğu gibi beş ve bir dakika önce haber verir, oradan iptal edilir.
- Saklanan şarkı sözleri diskte en çok 200 MB yer tutar. Dolunca en uzun süredir dinlemediklerin silinir; gecikmesini elle ayarladıkların kalır.

### Farklı

- Müzik adasını yukarı ya da aşağı çekince ada bir çarka dönüşür: önceki ve sonraki şarkılar da görünür, çark elini izler ve bırakınca bir şarkıda durur. İndirmeler ve ses çıkışları da böyle seçilir.
- Takvim paneli bütün ay açık ve Odaklan seçili olarak gelir. Ekrana sığmayacaksa yalnızca hafta görünür.
- Discord adasındaki odaların simgeleri ve adları daha ferah durur.
- Kur adası Discord adasıyla aynı yükseklikte.

### Düzeltilen

- Takvim ve indirme adasında tekerleği biraz fazla çevirince iki kez kaymaz. Önce geçiş biter, çevirmeye devam edersen sıradaki gelir.
- Takvim ve indirme adasını çekip bırakmadan geri getirince başladığın yerde durur. Fazla itsen de öbür tarafa kaymaz.
- Köşedeki ve kenardaki küçük adalar (gece ışığı, ışıklar) sürükleyince yerinden çıkar. Gece ışığını köşeye geri sürükleyince yine oraya oturur.
- Bir adayı en sağa ya da en sola sürükleyince oradaki ada yer verir; köşedeki gece ışığı da. Geniş adalar da en uca kadar gider.
- Ayın yanındaki ok, takvim açıkken yukarı bakar.

## 2.0.5

### Yeni

- İndirme adasında uygulamanın logosuna basınca o uygulamanın indirmeleri açılır: tarayıcıda indirilenler, Steam'de indirmeler sayfası. qBittorrent öne gelir. Paneldeki logolar da aynı işi yapar.
- Müzik adasına karışık çal ve tekrar düğmeleri eklenebilir: Ayarlar > Müzik ve sözler > Müzik adası.
- Çubuk bir ekrandan elle çekilebilir: bir adaya sağ tıkla, "Çubuk bu ekrandan çekilsin"i seç. Videonun altındaki düğmeler açığa çıkar. Fareyi ekranın kenarına götürünce çubuk kısa süre görünür. Aynı menüden "Çubuk bu ekrana geri gelsin" deyince kalır.
- İndirme yokken de saati çekince indirmelere dönülür ve o an aktif bir indirme olmadığı yazar.

### Farklı

- Yukarı aşağı ya da yana çekilen adalarda içerik fareyi izler. Bırakınca hangisine yakınsa o kalır, bırakmadan hiçbir şey değişmez. İndirmeler, ses çıkışı ve müzik adasında geçerlidir.
- Şarkı çalarken ses açıp kısınca seviye yalnızca medya düğmelerinin yerinde görünür. Sözler, şarkı adı ve sanatçı kalır.
- Müzik paneli, sözü olmayan bir şarkı gelince küçülmez.
- Ekranla senkronda Govee çubuklarının renkleri daha canlı, parçalar birbirinden daha ayrıdır.

## 2.0.4

### Farklı

- Bir uygulamanın simgesine basınca öbür ekrandaki penceresi de birlikte öne gelir. Orada tam ekran oyun ya da video varsa üstüne çıkmaz. Yeniden basınca yalnızca basılan ekrandaki küçülür.

### Düzeltilen

- Bilgisayar açılınca küçültülmüş olarak geri gelen tarayıcı penceresi çubukta görünür. Önceden açık olduğu hâlde hiçbir yerde görünmüyordu.

## 2.0.3

### Yeni

- Ekran senkronunda hangi ışıkların olacağını sen seçersin: Işıklar panelinde kartı açıp istemediğin ışığı kapat, diğerleri devam eder. Yeniden açınca senkrona katılır.

### Düzeltilen

- Ekran senkronu kapalı ışıkları artık açmaz.
- Kapalı bir ışık, odanın, birleşik ışıkların ya da tüm ışıkların rengi veya parlaklığı değişince açılmaz, kapalı kalır. Hepsi kapalıysa hepsi yanar.

## 2.0.2

### Yeni

- İki çubuklu Govee ışıklarında her çubuk üst üste birkaç ayrı renk gösterebilir: çubuğun üstü ekranın üstüne, altı altına uyar. Ayarlar > Işıklar > Ekranla senkron > Çubuktaki renk sayısı.

### Düzeltilen

- Senkron kapanınca ışıklar renkleriyle birlikte eski parlaklıklarına da döner.
- Bir odada tek bir ışık kapalıyken odanın parlaklığı değişince o ışık açılmış gibi görünmez.

## 2.0.1

### Yeni

- Tek kablodaki iki çubuklu Govee ışıkları (H6056, H6046, H6047, H6048) ekranla senkronda sağ ve sol diye ayrılabilir: sağ çubuk ekranın sağına, sol çubuk soluna uyar. Ayarlar > Işıklar > Ekranla senkron > İki çubuklu Govee'den "Sağ sol"u seç; çubuklar yer değiştirmişse "Ters"i seç.

### Düzeltilen

- Birleştirdiğin ışıklar ekranla senkrona da birlikte girer. Birleşik grup odanın tamamı değilse Govee geride kalıyor, yalnızca Hue ışıkları uyuyordu.
- Senkron sırasında Govee ışığını elle kısmak yeniden çalışır.

## 2.0.0

### Değişen

- Ekranla senkron çok daha hızlı: Hue ışıkları, Hue Sync'in de kullandığı eğlence alanı üzerinden saniyede 25 renk alır ve her ışık kendi yerindeki ekran parçasına uyar. Bunun için Hue uygulamasında bir eğlence alanı olmalı ve köprü bir kez yeniden eşleştirilmeli (Ayarlar > Işıklar > Bağlantıyı kaldır, sonra Eşleştir). Yapmazsan senkron eskisi gibi çalışır.
- Govee ışıkları senkronda daha sık renk alır ve daha az titrer.

## 1.4.8

### Yeni

- Farklı marka ışıkları birleştirme: Işıklar panelinin altındaki “Işıkları birleştir”e bas, ışıkları seç, bir ad ver. Hue ve Govee ışıkları tek kart olur; birlikte açılır, kısılır ve renk değiştirir, içinde her biri tek tek de ayarlanır. Çubuktaki ışık düğmesi de bu kartı ayarlayabilir. “Ayır” ile eski hâline döner.
- Ekranla senkron: Işıklar panelindeki “Senkronu başlat” ile Hue ve Govee ışıkları birlikte ekrandaki renklere uyar. Hangi ışıkların uyacağını karttaki küçük lambayla, hangi ekranın izleneceğini Ayarlar > Işıklar'dan seçersin. Işıklar kendi parlaklığını aşmaz, durdurunca eski rengine döner. Görüntü bilgisayardan çıkmaz.

## 1.4.7

### Yeni

- Ses çıkışı adada: ses simgesini yukarı ya da aşağı çekince ses kulaklıktan monitöre, monitörden kulaklığa geçer. Hangi cihazların sırada olacağını sen seçersin. Simge, sesin nereden çıktığını gösterir: kulaklıkta ses dalgalı kulaklık, monitörde hoparlörlü ekran. Ayarlar > Adalar > Ayrıntılar'dan açılır, başlangıçta kapalıdır.
- Kumandada ses çıkışı: telefondan bilgisayarın sesinin hangi cihazdan çıkacağını seçersin. Ayarlar > Telefon'dan açılır, başlangıçta kapalıdır.
- Karşılama: oturum açınca, bilgisayar uykudan uyanınca ya da ekran yarım saatten uzun kapalı kaldıktan sonra açılınca müzik adasında 4-5 saniye “İyi akşamlar” gibi adınla bir selam çıkar. Ayarlar > Genel > Temel'den açılır, başlangıçta kapalıdır.
- Kur adasında yön okları TCMB ve Altınkaynak'ta da var. TCMB bir önceki iş gününün kuruyla, Altınkaynak önceki günün son fiyatıyla karşılaştırılır; panelin altında hangi güne ve saate göre olduğu yazar.
- Kumandada sözleri büyüt: sözlerin altındaki okla ya da okun çevresini, şarkının adını aşağı çekerek sözler büyür, yukarı çekince küçülür; her şey parmağını izler. Altta kapak, şarkının adı, önceki, durdur, sonraki, ses ve ses çıkışı kalır. Ses düğmesine bir kez dokununca ses çubuğu gelir, bir daha dokununca ses susar. Uzun şarkı adları kayar. Kapak açıkken de şarkının adından ya da kapaktan aşağı çekmek yeter; kapak şarkının adının yanına iner. Şarkının sözü yoksa yerinde kapak durur.
- Kumandada parmakla: kapağı yukarı fırlatınca yukarıdaki adaya uçar ve sözler gelir, en üstten aşağı çekince geri döner. Kapağı yana kaydırınca sonraki ya da önceki şarkıya geçer. Düğmelerin olduğu yerden yukarı çekince şarkı listesi açılır.
- Bildirimler saatin adasında: ada mesaj sığacak kadar genişler, uzun mesaj iki satır olur, müzik adası rahat kalır. Art arda gelenler sıraya girer ve tek tek geçer, köşede kaç tane kaldığı yazar. Fareyi üstünde tutarsan bekler. Bir anda çok gelirse ilk altısı gösterilir, kalanı “94 bildirim daha geldi” diye tek satırda söylenir; hepsi ana panelde durur. Ayarlar > Bildirimler'den kapatılıp müzik adasına alınabilir.
- Bildirim sesi: kısa ve yumuşak iki nota, hiçbir ayarda çok yükselmez. Yüksekliğini kaydırırken duyarsın. Art arda gelenler için bir kez çalar, rahatsız etme açıkken ve ekran paylaşırken çalmaz. Ayarlar > Bildirimler'den açılır, başlangıçta kapalıdır.
- Kumandada altta üç sekme: Sırada, Sözler ve Listeler, başparmağının altında. Sırada ve Listeler yukarı çekince de açılır. “Telefonda aç” üç nokta menüsüne taşındı.
- Kumandada kapağın sağ yarısına çift dokununca şarkı 10 saniye ileri, sol yarısına dokununca 10 saniye geri gider; dokunmaya devam ettikçe 10'ar saniye eklenir.
- Smooth'u yeniden başlat: Ayarlar > Hakkında'da ve sağ tık menüsünde. Kapanıp hemen geri açılır, süren zamanlayıcı devam eder.

### Değişen

- Windows açılınca Smooth öbür programların sırasını beklemez, oturum açılır açılmaz başlar. Görev Yöneticisi'nin başlangıç listesinde artık görünmez, Ayarlar > Genel'den açılıp kapatılır.
- İndirme başlayınca saatin adasında 4-5 saniye görünüp kaybolur. İndirmeler zaten öndeyse yenisi yukarıdan adaya düşer.
- İndirme adasını hızlıca yana çekmek biten dosyalarda da öncekine ve sonrakine geçer. Dosyayı adadan almak için önce kısa bir an basılı tut; tek indirme varsa beklemeden çekebilirsin.
- Uygulama adasını daraltınca kapalı uygulamalar soldaki dört karenin içine uçar, genişletince oradan çıkar. Açılan ve kapanan uygulamalar yerinde, daha yumuşak gelip gider.
- Tarayıcıda önceki ya da sonraki düğmesi yoksa müzik adasında yeri boş kalmaz.
- Ses dalgası vuruşlara daha hızlı sıçrar, sonra yumuşakça düşer.
- Müzik panelini iğneleyince panel kendiliğinden en uzun boyuna gelir ve öyle kalır; şarkı sözü olmasa da küçülüp büyümez. Boyunu yine çekerek değiştirebilirsin.
- Panellerin köşesindeki küçültme oku ve adalardaki düğmeler artık yanlarındakinin üstüne taşmaz.
- Kumandada sessiz düğmesi, ses çubuğu ve ses çıkışı tek parça oldu. Alttan açılan kutular artık bütün bir kart; neresinden tutarsan tut aşağı çekince kapanır. Şarkı listesi başlığından yukarı çekilince büyür.
- Ses çıkışını çekip bıraktıktan sonra adanın eski hâline dönmesini beklemen gerekmez, üstüne tıklaman yeter.

### Düzelen

- Ekran kapanıp açılınca çıkan "A toolbar is already hidden" (Taskbar) kutusu artık çıkmıyor.

## 1.4.6

### Yeni

- Telefonda kumanda sayfası: iPhone'un ana ekranından açılır. Kapak, şarkıyı sarma, parmakla kaydırırken değişen ses, harf harf yanan sözler, sıradakiler (taşıma ve çıkarma), beğenme ve çalan şarkıyı bir listeye ekleme. Sol üstte müzikle dalgalanan ada durur; ona ya da kapağa basınca kapak oraya uçar ve sözler açılır; bir söze basınca şarkı oraya gider. Hareketli kapağı olan şarkılarda kapak telefonda da hareket eder. Ayarlar > Telefon > Kumanda sayfası'ndan açılır, başlangıçta kapalıdır.
- Kumanda sayfası yalnızca ev ağında ve şifreli çalışır. Telefon bir kez, bilgisayarda çıkan 6 haneli kodla eşleştirilir ve ayarlardan tek tıkla çıkarılır. Yalnızca müziği yönetir; bilgisayar kilitliyken hiçbir şey yapmaz.
- Kumandada Listeler: Aeri'deki kendi listelerin adı ve kapağıyla kendiliğinden gelir, dokununca çalar. Beğenilenler ve gizli listeler bilgisayarda açılır, çalmayı oradan başlatırsın.
- Kumandada bir tarayıcıya geçince resmi kendiliğinden sol üste gider, söz aranmaz; müzik programına dönünce ekran eski hâline gelir.
- Tekerlekle ses açıp kısarken ada küçülmüyor; fare adada kaldığı için arkadaki simgelerin ya da sayfanın boyu değişmiyor.
- Yazdıkça şarkı arama: kumandada Şarkılar'daki, bilgisayarda müzik panelindeki büyüteçten. Bulduğun şarkı Aeri'de çalar; + çalan şarkının hemen ardına, yanındaki liste işareti en sona ekler.
- Tekrar dinle: YouTube Music'in önerdiği şarkılar telefonda Listeler'in başında, PC'de arama açılınca görünür. Telefonda ayarlardan açılır.
- Kumandada bir şarkıya basılı tutunca çalma, sıraya ekleme ve sıradan çıkarma seçenekleri parmağının altında açılır. Yazdığın, hesabın olmadan YouTube Music'e sorulur.
- Kumandada uyku zamanlayıcısı: seçtiğin sürede bilgisayardaki müzik durur, telefon kapalı olsa bile. Sağ üstteki aydan açılır. Müzik çalarken telefon ekranı da kendiliğinden kilitlenmez. Düğmelere dokununca, ses ya da şarkı çubuğunu kaydırınca, sıradaki bir şarkıyı taşıyınca telefon hafifçe titreşir.
- Kumandada Kilit ekranında göster (deneme): şarkı, kapak ve durdur/geç düğmeleri iPhone'un kilit ekranına ve Denetim Merkezi'ne gelir. Başlangıçta kapalıdır; açıkken telefonda çalan başka sesi durdurur.
- Müzik panelinde Listeler: Aeri'deki kendi listelerin Sözler ve Sıradakiler'in yanında durur, tıklayınca Aeri'de çalar.
- İstersen kumanda tarayıcıdaki medyayı da yönetir. Kumandanın üç nokta menüsünden ya da ayarlardan açılır, başlangıçta kapalıdır.
- İstersen Smooth açıldığından beri Aeri'de çalan şarkılar da kumandada görünür. Başlangıçta kapalıdır.
- Bir bildirime basınca uygulamanın kendisi değil, bildirimin geldiği sohbet ya da sayfa açılır (uygulama destekliyorsa).
- Uygulama simgelerindeki sayılar çubuğun renginde ve tam ortada; programların kendi çizdiği kırmızı sayılar da öyle.
- Saatin yanındaki piller için iki yeni görünüm: "Çubuk" simgenin yanında dik bir çubuk gösterir, "Dolan"da simgenin kendisi şarj kadar dolar. Ayarlar > Adalar'dan seçilir. Halkalar adanın yuvarlak ucuna oturuyor, "Pil" görünümü de diğer simgelerin boyuna indi. Pil adasının adı artık Şarj.
- Adaların pencereleri artık müzikteki gibi adanın içinden büyüyerek açılıyor ve adaya geri kapanıyor. Pencere, içindekiler okunabildiği sürece ada kadar geniş.
- Uygulama simgelerinde okunmamış sayısı ve kopyalama ya da indirme ilerlemesi görünür. Ayarlardan kapatılır.
- İndirme adası: İndirme başlayınca saatin adasında görünür, ada büyüyüp küçülmez; yüzde ilerledikçe içi dolar. Yukarı ya da aşağı çekince saate, bir daha çekince indirmeye dönersin; saat öndeyken altındaki ince çizgi indirmenin nerede olduğunu gösterir. İndirme bitince saat kendiliğinden geri gelir. Yana hızlıca çekmek indirmeler arasında geçer. Aynı anda birden fazla programdan iniyorsa sayısı yazar. Kendi adası olsun istersen Ayarlar > Bildirimler'den ayır. Tarayıcıların yanında Steam ve qBittorrent indirmeleri de gelir; ikisi için de bir ayar açman gerekmez. Biten dosya orada bekler: tıklayınca açılır, adadan çekip başka bir pencereye bırakabilirsin.
- Açılan indirme listesinde her kaynağın kendi kartı var: başlığına tıklayınca katlanır. Steam oyunlarında yüzde, hız, kalan süre ve ne kadarının kurulduğu da görünür.
- qBittorrent indirmeleri adadan durdurulup sürdürülebilir. Bunun için qBittorrent'in web arayüzü yalnızca bu bilgisayara açık ve API anahtarlı olmalı; adımlar ayarlarda yazar.
- Her adanın sağ tık menüsünde "Bu ekranda gösterme" var, indirme ve kronometre adalarında da.
- Adaya sağ tıklayıp Ayarlar deyince o adanın ayarları açılır.
- Tarayıcıda durdurulmuş ve Smooth açılmadan önce başlamış indirmeler de adada görünür.
- Listelerin hepsinin bir sınırı var, hiçbiri arka planda sonsuza kadar uzamaz.
- Kumandada müzik programı ile tarayıcı arasında geçerken ve sayfa açılırken düğmeler artık bir an üst üste yığılmaz.
- İndirmeler dururken ya da ada hiçbir ekranda yokken Smooth, Steam ve qBittorrent'in dosyalarına boşuna bakmaz.
- Steam bildirimleri artık adaların altında kalmaz, üstlerinde açılır.
- Steam'i "Görevi sonlandır" ile kapatınca kendiliğinden geri açılmaz.
- Ekran kartı adası: yük, bellek ya da sıcaklık. Ayarlar > Adalar'dan eklenir.
- Piller saatin yanında: kulaklık, fare ve telefon saatin adasında halka ya da pil olarak durur, şarja göre yeşil, turuncu ve kırmızı olur. Ayarlar > Adalar'dan seçilir; açıkken ayrı pil adası çıkmaz.
- Pano listesindeki bir resmin içindeki yazı, resmi seçince çıkan Yazıyı kopyala düğmesiyle kopyalanabilir; resim bilgisayardan çıkmaz. Kopyalanan bir link kare kod olarak gösterilip telefonla okutulabilir.
- Takılı USB bellek ve diskler hızlı ayarlarda görünür, oradan güvenle çıkarılır.
- Kronometre: ana paneldeki Kronometre düğmesiyle başlar. Kronometre ve zamanlayıcı artık müzik adasında değil, onun yanında çıkan kendi küçük adasında durur; duraklatma, tur alma ve bitirme düğmeleri oradadır. Adaya basınca turların listesi açılır, en hızlısı yeşil, en yavaşı kırmızıdır.

- Birden fazla ekranda parlaklık: hızlı ayarlarda çubuğun yanındaki Hepsi, 1, 2 düğmeleriyle bütün ekranlar birlikte ya da tek tek ayarlanır.

### Farklı

- Bilgisayar kapalı ya da uykudayken kumanda siyah ekranda beklemez; Bilgisayara ulaşılamıyor yazar ve bilgisayar gelince kendiliğinden açılır.

- Telefondan ses değiştirince yalnızca şarkının sesi değişir, oyun ve Discord aynı kalır. "Telefondan en yüksek ses" ayarı bu yüzden kalktı.
- Telefonda tek bir Ses düğmesi yeter: listeden Sustur, %25, %50 gibi bir satır seçilir. Tarifi Ayarlar > Telefon > Talimatları aç'ta.
- Pano listesi ve içindeki yeni resimler diske şifreli yazılır, yalnızca senin Windows hesabın açabilir. Şifre ve erişim anahtarına benzeyen yazılar listeye alınmaz. Daha önce kopyalanmış resimler olduğu gibi kalır. Eski bir sürüme dönersen pano listesi orada boş görünür.
- Ekran paylaşılırken ya da kaydedilirken bildirimler adada çıkmaz. Ayarlardan kapatılır.

### Düzeltilen

- Smooth üst üste üç kez çökerse yeniden açılmaz, Windows'un görev çubuğunu geri verir.
- Açılışta ve gizli simgeler alınırken büyütülmüş pencereler artık defalarca yer değiştirmez.
- Yapılacaklar, pano ya da ayarlar dosyasındaki tek bozuk kayıt bütün listeyi boşaltmaz; o anda meşgul olan bir dosyanın üstüne boş liste yazılmaz. Telefon, ışıklar ve Discord eşleşmesi de bu yüzden kaybolmaz.
- Yanıt vermeyen bir müzik programı müzik adasını kilitlemez.
- Boyutunu olduğundan çok büyük gösteren bir resim Smooth'u kapatmaz.
- Ekran kapanıp açılınca adalar yerine oturur; çizilemeyen bir ada ötekileri bozmaz.
- Daha az iş: mikrofonlar gereksiz yere açılmaz, başlığı sürekli değişen pencereler listeyi yormaz, monitöre her parlaklık adımında soru sorulmaz, sayısı değişmeyen ölçümler ve söz değişince pil adası yeniden çizilmez, ekran kapalıyken seyrek bakılır.
- Windows programları tam adresiyle başlatılır; güncelleme için dışarıdan bir program çağrılmaz.

## 1.4.5

Bu sürüm yalnızca acil bir düzeltme içindir, güncellemen iyi olur.

### Düzeltilen

- Bildirimler varken Windows'un diske durmadan yazması durdu. Dakikada gigabaytları bulabiliyordu.

## 1.4.4

### Yeni

- Kurulum talimatları: telefon, Discord, ışıklar, müzik, takvim ve ilk adımlar için ayrı ayrı metin dosyaları. İlgili ayar sayfasındaki “Talimatları aç” düğmesiyle ya da Ayarlar > Kurulum talimatları'ndan açılır, bu bilgisayarda durur.
- Ayarlarda arama: solda üstteki kutuya ya da doğrudan klavyeden yaz, bulunan ayarı olduğu yerde değiştir. Başlığına basınca kendi sayfası açılır.
- Ayarlarda bölümler başlığına basınca açılıp toplanır. İlk açılışta hepsi kapalıdır, sonra bıraktığın gibi kalır.
- Telefondan kumanda: Smooth hatayı telefona ayrıca söyler. Kestirme böylece iş olunca yalnızca titrer, bildirimi ancak hata olunca gösterir. Nasıl yapılacağı telefon talimatında.
- Windows tuşuna basıp ayar sayfasının adını yazınca o sayfa açılır.

### Farklı

- Ayarlar yeniden düzenlendi: sayfalar solda Temel, Paneller, Bağlantılar ve Yardım başlıkları altında. Telefon, Discord, Işıklar, Adalar ve Müzik artık kendi sayfasında. Uzun açıklamalar talimat dosyalarına taşındı.

## 1.4.3

### Yeni

- Müzik panelinde iğne düğmesi: basınca panel müzik adasının üstünde açık kalır, başka yere tıklamak kapatmaz. İğneye ya da müzik adasına basınca kapanır. Tam ekran bir pencere varken çekilir, sonra geri gelir.
- İğnelenen müzik paneli üst kenarındaki çizgiden sağa sola çekilir, müzik adası da onunla birlikte ekranın köşesine kadar gider. Öbür adalar yer açar. İğne çıkınca ikisi de eski yerine kayar.
- Müzik adası yukarı çekilince sıradaki şarkıların, aşağı çekilince önce çalanların adı görünür. Her çekiş bir şarkıdır. Çalan şarkı değişmez; bırakınca 5 saniye sonra ada ona döner. Aeri'de renkli dalgaya basınca adına bakılan şarkı çalar. Sıradakileri yalnızca Aeri söyler, son çalan iki şarkı her oynatıcıda görünür (Smooth açıldığından beri çalanlardan). Yana çekmek eskisi gibi şarkıyı değiştirir.
- Aeri'nin sıradaki şarkılarından birine sağ tıklayınca “Sıradaki olarak çal” çıkar: şarkı çalanın hemen arkasına geçer, öbürleri sırada kalır.
- Sıradaki şarkılar, sağlarındaki iki çizgiden tutulup yukarı aşağı taşınır. Listenin ucuna gelince liste de kayar.
- Müzik panelinde Aeri'den çalan şarkıya sağ tıklayınca “Sıraya ekle” ve “Sıradaki olarak çal” çıkar.
- Yunan, Kiril ve Kore alfabesiyle yazılmış sözlerin Türkçe okunuşu yazılır: adada okunuşu, panelde orijinal sözün altında. “Она хорошо говорит” için “Ana haraşo gavarit”. Yaklaşık bir okunuştur ve bilgisayarda yapılır, hiçbir yere bir şey sorulmaz. Japonca, Çince ve Arapça gibi dillerde yalnızca Aeri biliyorsa yazılır. Ayarlardan kapatılır.
- Apple Music de sözleri gösterilen oynatıcılar arasında; ayarlardan seçilir.
- Telefondan kumanda: iPhone'un Kestirmeler uygulamasıyla ev ağından çal, duraklat, sonraki, önceki, ses ve “bunu PC'de çal”. Bilgisayarda çalan şarkı telefonda da açılabilir. Tarayıcıdaki videolara dokunmaz, tarayıcı da açmaz; adada tarayıcı varken telefondan komut gelince ada müzik uygulamasına geçer. Varsayılan olarak kapalıdır, Ayarlar > “Hava durumu, hesaplar” sayfasından açılır. Yalnızca anahtarı bilen telefon komut verebilir, bilgisayar kilitliyken hiçbiri çalışmaz ve telefondan ses en çok %60 olur (değiştirilebilir). Kestirmelerin nasıl yapılacağı [burada](https://github.com/Quadrazld/smooth/blob/main/docs/iphone-kestirmeler.md) yazar.
- Telefondan “Sesi kapat” bilgisayarın bütün sesini değil, yalnızca müzik uygulamasını susturur. Müzik adasında kapağın yerine susturuldu işareti kayarak gelir, ses açılınca kapak geri döner. İşarete basınca da ses açılır. Uygulama ses karıştırıcısından susturulduğunda da aynı işaret çıkar.

### Farklı

- Müzik adasında tarayıcı varken yukarı çekmek o sekmeyi öne getirir, aşağı çekmek penceresini küçültür; Discord adasındaki gibi, tarayıcının simgesi yükselir ya da batar. Müzik uygulamalarında yukarı ve aşağı çekmek eskisi gibi sıradaki ve önceki şarkı adlarını gösterir.
- Masaüstünü göster düğmesi artık hangi yöne çekilirse çekilsin gece ışığını açar ya da kapatır.
- Müzik dalgası artık 5 yerine 7 çubuk, kapladığı yer aynı. Kapağın iki rengini taşır: çoğu ana renkte, arada bir çubuk kapakta öne çıkan renkte. Müzik çaldıkça bunlar yana kayar. Koyu kapakta tonlar da daha koyudur, siyah beyaz kapakta gridir. Arkadaki dolgu ana renktedir. Başka bir şarkının adına bakarken dalga o şarkının kapak renklerine döner.
- Müzik panelinde sözlerin başında ve sonunda kocaman boşluk kalmaz: sözler en üstten başlar, okunan satır ortaya gelince liste kaymaya başlar, son satırlar da alta doğru iner.

### Düzeltilen

- Discord adası çekilirken altındaki düğmenin çerçevesi animasyonun üstünde kalmaz.
- Sözler bazen şarkının daha uzun bir versiyonundan alınıyor ve çok geç geliyordu (örneğin Punkrocker). Şarkı bittikten sonra da süren sözler artık kullanılmaz, daha önce kaydedilmiş olanlar şarkı çalınca yeniden aranır.

## 1.4.1

### Yeni

- Işıklar düğmesi basılı tutulup yukarı çekilince ışıklar açılır, aşağı çekilince kısılır. Hangi odanın ayarlanacağı ışık panelinde, adının yanındaki lamba simgesinden seçilir; seçilmezse hepsi ayarlanır. Düğme gece laciverti dolar ve yüzde sayısını gösterir, sonra da öyle kalır. En altta ışıklar söner.
- Masaüstünü göster düğmesi yukarı çekilince Windows'un gece ışığı açılır, aşağı çekilince kapanır. Çekerken güneş batıp ay doğar, altında gece ışığının kendiliğinden kapanacağı saat yazar. Düğme sonra da gece ışığı açıkken ay, kapalıyken güneş gösterir.
- Müzik adasının arkası şarkı ilerledikçe kapağın rengiyle soldan sağa dolar.
- Şarkı değişince müzik adasındaki yazılar yana kayarak yenisine geçer: sonraki sağdan, önceki soldan gelir. Arka arkaya değiştirilince kaldığı yerden devam eder.
- Müzik adası yana çekilip tutulunca şarkı sarılır: sağda ileri, solda geri, tuttukça hızlanarak. Ortaya yaklaşınca durur, bırakınca oradan çalar. Çekip hemen bırakmak eskisi gibi şarkı değiştirir.
- Durdurulmuş şarkı ileri ya da geri sarılınca, sonraki ya da önceki şarkıya geçilince müzik kendiliğinden başlar.
- Discord adası yukarı çekilince Discord öne gelir, aşağı çekilince simge durumuna küçülür. Çekerken logosu adanın içinde yükselir ya da batar.

### Farklı

- Sözler müzik adasında gösteriliyorsa ada hep aynı boyda durur, şarkı değişince ya da söz gelince küçülüp büyümez.
- Birden çok penceresi olan uygulamanın simgesine basınca da pencere öne gelir, öndeyse simge durumuna küçülür; eskiden pencereler arasında gezerdi. Yalnızca basılan ekrandaki pencerelere bakılır, öbür ekrandaki yerinde kalır.

### Düzeltilen

- Adalar boş yerlerinden tutulunca da çekilir ve taşınır.
- Ekranı kaplayan bir pencere simge durumundan geri gelirken artık öbür ekranda değil, en son durduğu ekranda açılır.

## 1.4.0

### Yeni

- Büyütülmüş müzik adasındaki sözler de adadaki gibi harf harf, söylendikçe parlar. Sözü bulunan her oynatıcıda çalışır.
- Müzik paneli üst kenarındaki çizgiden sürüklenerek uzar ya da kısalır. Çizgiye tıklamak en uzun ve en kısa hâl arasında geçiş yapar.
- Söylenen satır listede hep ortada durur.
- Müzik adası sola çekilince sonraki, sağa çekilince önceki şarkıya geçer. Büyütülmüş panelde kapağın olduğu kısım da çekilebilir. Adayı taşımak için önce kısa süre basılı tutmak gerekir.
- Aeri'de sıradaki şarkıların yanında kapak resmi görünür. Aeri'nin bilgisayarda sakladıkları kullanılır, eksikler küçük boy indirilip en çok 200 MB yer tutacak şekilde saklanır. Ayarlardan kapatılabilir.
- Karışık çalma ve tekrar düğmeleri, buna izin veren öbür oynatıcılarda da çıkar.

### Bilinen

- Sıradaki şarkılar yalnızca Aeri'de listelenir, çünkü öbür oynatıcılar bu listeyi Windows'a vermez.

## 1.3.0

### Yeni

- Uygulamalar adasının ucunda küçük bir ok var: basınca yalnızca açık uygulamalar kalır, bir daha basınca sabitlenenler geri gelir.
- Müzik adasında resme, Discord adasında oda adına ikinci basış o pencereyi küçültür.
- Bildirimler sekmesinin yanında hepsini temizleyen düğme.
- Hava durumunda yenile düğmesi.
- Işıklar panelinde hangi odaların görüneceği ve hangisinin en üstte duracağı ayarlardan seçilir.
- Discord'da ekran paylaşırken adada işaret çıkar, sağ tık menüsünden yayın başlatılıp durdurulur. Varsayılan kapalıdır ve Discord'dan yeni bir izin ister.
- Büyütülmüş müzik adasında sözlerin tamamı görünür, yanındaki çubukla ya da tekerlekle gezilir. Bir satıra basınca şarkı oraya gider.
- Aeri'de sıradaki şarkılar listelenir, basınca o şarkı çalar. Yanında karışık çalma ve tekrar düğmeleri var. Ayarlardan Aeri bağlantısı açık olmalı.
- Günlük: Ayarlar > Genel'den açılır, sol üst köşede yuvarlak bir + düğmesi çıkar. Kapak rengi, kilit, kâğıt, yazı tipi, yazı rengi ve sticker seçilir. "Bitir" yazdıklarını tarihi ve saatiyle arşivler, tarihe basınca o sayfa açılır.
- Günlük istenirse 6 haneli şifreyle kilitlenir. Şifre unutulursa güvenlik sorusuyla açılır. Yazılar yalnızca bu bilgisayarda durur.

### Farklı

- Zamanlayıcı, bilgisayarı kapatma, pano, yapılacaklar, bildirimler ve takvim saate basınca açılır. Müzik adası yalnızca müziği açar.
- Bilgisayarı kapatma süresi ve zamanlayıcı Smooth kapatılsa da sürer. Kapanmadan önce uyarır, oradan iptal edilir. Bilgisayar yeniden başlarsa iptal olur.
- Sözler görünürken müzik adası kısa satırlı şarkılarda daralır.

### Düzeltilen

- Bir panel açılınca öbür adalar ona doğru toplanmıyor.

### Bilinen

- Günlüğün hem şifresi hem güvenlik sorusunun cevabı unutulursa yazılar geri getirilemez.
- Günlüğün adı, anı sayısı, son yazı günü ve günün ruh hali kilitliyken de görünür.
- Discord yalnızca senin yayınını bildirir, odadaki öbür kişilerinkini bildirmez.
- Aeri'de sözler şarkının önünde gidebilir, çünkü Aeri Windows'a şarkının yüklenmeye başladığı anı bildirir. Gecikme şarkıya göre elle ayarlanabilir.

## 1.2.2

### Yeni

- Birden fazla oynatıcı açıkken müzik adasında da küçük bir geçiş düğmesi var, bunun için adayı büyütmek gerekmez.

## 1.2.1

### Yeni

- Şarkı sözlerindeki dalga Spotify'da ve öbür oynatıcılarda da satır boyunca yayılır. Unison'da kelime zamanı olan şarkılarda kelimeler tam söylendikçe parlar.

### Farklı

- Sözler önce Unison'a, onda yoksa LRCLIB'e sorulur. Daha önce çalınan şarkıların sözleri bir kez yeniden aranır.

### Bilinen

- Kelime zamanı bulunmayan şarkılarda dalga tahminidir, uzatılan kelimelerde şarkıcıdan biraz ayrılabilir.

## 1.2.0

### Yeni

- Discord'da odaya katılma düğmeleri: seçtiğin en çok 8 oda, hiçbir odada değilken adada durur, tıklayınca girersin. İçeride kaç kişi olduğu yazar, üstüne gelince isimleri görünür. Bir odadayken adaya sağ tıklayınca öbürüne geçilir. Odalar Ayarlar > Hava durumu, hesaplar > Discord'da seçilir.
- Ödeme hatırlatıcısı: Ödeme, Tarih ve Durum sütunları olan bir Excel tablosunu okur. Ödemeler takvimde görünür, bir gün önce ve ödeme günü hatırlatılır, ödenmeyen bir ödeme başka güne ertelenebilir. Tablo yalnızca okunur ve bilgisayardan çıkmaz. Yolu Ayarlar > Hava durumu, hesaplar > Ödemeler'e yazılmadıkça kapalıdır.

### Farklı

- Discord adası müzik adasıyla aynı boyda.
- Ayarlarda ekranlar masadaki gibi soldan sağa sıralanır.
- Sisli havanın simgesi beyaz bir kare yerine altında sis olan bir bulut.

### Bilinen

- Odadaki kişi sayısı yalnızca sen hiçbir odada değilken görünür.
- Ödeme işareti "Saat ve durum" adasındadır; o ada kapalıysa yalnızca bildirim gelir.

## 1.1.0

### Yeni

- Adadaki şarkı sözleri Aeri'deki gibi harf harf, söylendikçe parlar. Aeri çalarken kelimelerin zamanı Aeri'nin bilgisayarda sakladığı sözlerden okunur, bunun için internete bağlanılmaz.
- Discord adasında kişiye sağ tıklayınca o kişinin sesini kaydırıcıyla ayarlama ve yalnızca sende susturma.
- Discord adasında "+N" yazısına tıklayınca odadaki herkesin listesi.
- Discord adasında sunucu ya da oda adına sağ tıklayınca "Kanaldan ayrıl".

### Farklı

- Söz satırı söylenmeden az önce soluk belirir, okumaya vakit kalır.

### Bilinen

- Kelime zamanı olmayan şarkılarda ve öbür oynatıcılarda kelimeler satır başında hızlıca art arda yanar.
- Bir kişinin sesi adadan değiştirilince gerçekten değişir, ama Discord kendi kaydırıcısını yenilemez.

## 1.0.0

Orijinal 0.6.0'ın üstüne eklenen adalar, sözler, ışıklar ve düzeltmelerle bu artık kendi başına bir sürüm, numarası da öyle.

### Yeni

- Saat ve tarih adası: saat üstte, altında "Pzt 28 Aralık". Ayarlar > Çubuk'tan açılır, kapalı gelir.
- Takvimde ayın kaçıncı ay olduğu yazar. "Bütün aylar" düğmesi 12 ayı numarasıyla gösterir, tıklanan aya geçer.
- Ağ etkinliği: Ayarlar > Gizlilik'te hangi özelliğin hangi adrese ne sıklıkla bağlandığı ve en son ne zaman bağlandığı.
- Müzik adası da sürüklenebilir.

### Farklı

- Sürüklenen ada, arasına bırakıldığı gruba katılır: sol, orta ya da sağ.

### Düzeltilen

- Sağa ya da sola yaslanan adaların ortadakilerin altında kalması.

## 0.6.107

### Farklı

- Pil adasındaki piller dikey ve simgelerle aynı boyda, ada daha dar. Çubuklar %50 ve üstünde yeşil, altında turuncu, %25 ve altında kırmızı.
- Kulaklığın mikrofonu tuşundan kapatılınca kırmızı mikrofon, kulaklık simgesinin yanında değil yerinde çıkar.

### Bilinen

- Arctis Nova 4 mute tuşunu bilgisayara bildirmiyor (gerçek cihazda denendi), o yüzden onda mikrofon simgesi çıkmaz.

## 0.6.106

### Yeni

- Bilgisayarı belirli bir süre sonra kapatma: müzik adasını açınca odaklanma satırının altında. Kapanmadan 5 dakika ve 1 dakika önce uyarır, iptal edilebilir.
- Kurlar için kaynak seçimi: serbest piyasa, TCMB ya da Altınkaynak. Adaya tıklayınca kaynak ve gösterilecek fiyat (alış, satış, TCMB'de efektif alış ve satış) seçilir.
- Discord adasında sunucu ya da oda adına tıklamak Discord'u o kanalda açar, bir isme tıklamak o kişinin profilini.

### Farklı

- TCMB'ye günde bir kez, kurları belirledikten sonra bakılır.

### Düzeltilen

- Arama, müzik adasında değil Başlat düğmesinin üstünde açılır.

## 0.6.105

### Yeni

- Kulaklığın mikrofonunu üzerindeki tuşla kapatınca pil adasında yanında kırmızı mikrofon simgesi çıkar. Arctis Nova 7 Gen 2 içindir; Arctis Nova 4 için de eklendi, ama henüz gerçek cihazda denenmedi.

## 0.6.104

### Yeni

- Discord adasında mikrofonu ya da kulaklığı kapalı olanların yanında simgesi görünür.

### Farklı

- Discord adasında ilk sırada her zaman siz varsınız, yanınızda en fazla üç kişi daha.
- Şarkı sözleri, süresi biraz farklı olan kayıtlarda da aranır. Bulunamamış şarkılar bir kez daha sorulur.

### Düzeltilen

- Spotify'da şarkı başladıktan hemen sonra sözlerin kaybolması.
- Bir ekranda oyun açıkken öbür ekrandaki şarkı sözlerinin durması.

## 0.6.103

### Yeni

- Güncelleme düğmesi: Ayarlar > Hakkında > Güncellemeleri denetle. Yalnızca bu projenin sayfasından alır ve siz basmadan kurmaz.
- Govee ışığı bulunamazsa IP adresi elle yazılabilir: Ayarlar > Hava durumu, hesaplar.
- Govee bulunamadığında güvenlik duvarı engelliyor olabilirse panel bunu söyler.

### Farklı

- Govee ışıkları artık bilgisayarın bağlı olduğu bütün ağlarda aranır, VPN açıkken de.

### Düzeltilen

- Kurlar, site yanıt vermezse son alınan fiyatları gösterir, Smooth yeniden başlasa bile. Ayrıca sitenin ikinci adresine de sorar.

## 0.6.102

### Yeni

- Discord adası: ses kanalındaki kişiler, kimin konuştuğu, mikrofon ve sağırlaştır düğmeleri. Ayarlar'dan açılır, kapalı gelir.
- Işıklar adasında Govee ışıkları. Govee Home uygulamasında ışığın "LAN Control" ayarı açık olmalı. Gerçek ışıkla henüz denenmedi.
- "Tüm ışıklar" kartı: Govee ve Hue ışıklarını birlikte açar, kapatır ve kısar.
- Işıklara renk seçme: dört beyaz, dört renk. Hepsine birden ya da tek tek.
- Pil adasında SteelSeries Arctis Nova 4 ve Rival 3 Wireless Gen 2. Gerçek cihazda henüz denenmedi.
- Kurlar adasında yenile düğmesi.

### Düzeltilen

- Aeri'de Ctrl ve tekerlekle ses %100 yapılsa bile kısık kalabiliyordu.
- Discord açılışta hazır değilse ada sonradan yeniden dener.

## 0.6.101

### Yeni

- Uygulamaya sağ tıklayınca kendi menüsü de çıkar: Steam'de mağaza, kütüphane ve son oyunlar, tarayıcıda gizli pencere, Terminal'de profiller. Hepsi kendi logosuyla.
- Menüde son açılan dosyalar, istersen. Ayarlar > Çubuk'tan açılır, kapalı gelir.
- Menüye kendi satırlarını ekleyebilirsin (`config.toml` içinde `[[actions]]`).
- Her monitörün kendi ada düzeni var. Ekran numaraları Windows'takiyle aynı.
- Kapsüldeki resme tıklayınca çalan uygulama öne gelir.

### Farklı

- Ayarlar penceresi sürüklenebilir ve başka yere tıklayınca kapanmaz.
- Resimler bellekte daha az yer tutar.

## 0.6.100

[fursonek/smooth](https://github.com/fursonek/smooth) 0.6.0 üzerine kurulu kişisel bir sürüm. Yeni bölümlerin yazıları yalnızca Türkçedir.

### Yeni

- Işıklar adası: Philips Hue oda, bölge ve ışıklarını aç, kapat, kıs. Köprüyle yalnızca ev ağında konuşur.
- Pil adası: kulaklık, fare ve telefonun şarjı, azalınca bir uyarı.
- Kurlar adası: dolar, euro ve gram altın.
- Çalan şarkının sözleri, müzikle birlikte akar. Spotify ve tarayıcıda da çalışır.
- Aeri için beğeni düğmesi ve kendi sesi. Müzik adasında önceki, sonraki ve oynat düğmeleri.
- Oynatıcı kartında çalan uygulamanın kendi sesi.
- Her ekranda farklı adalar, istenirse kenara yaslı.
- Panellerin köşesinde, paneli çubuğa indiren küçük bir ok.

### Farklı

- Bu sürüm kendini güncellemez ve yeni sürüm aramaz. Yenisi çıkınca buradan indirilir.

## 0.6.0

### New

- Smooth speaks 16 languages: English, Czech, German, Spanish, French, Italian, Hungarian, Polish, Portuguese, Vietnamese, Turkish,
  Russian, Japanese, Korean, and Chinese in both ways of writing. It follows the language of Windows, or the one you choose under
  Settings → General.
- "Dentist tomorrow 3pm" works in all of them, and so does a timer. Smooth also understands the languages of the keyboards you have
  installed.
- A button in the corner shows the desktop, and a second click brings your windows back. Turn on "Show desktop" under Settings → Bar →
  Islands. It can be dragged along the bar like the others.
- Win and Alt+Tab can open Smooth in full-screen games too. They follow what you chose under Settings → Shortcuts.
- Win+N opens the notifications, Win+Ctrl+V the volume of each app, and Ctrl+Esc opens Start.
- The clipboard list has a button that clears everything you did not keep, and buttons to copy, keep and delete on the chosen row.
- The limits of Claude can come from the Claude app, without Claude Code. Choose it under Settings → AI limits.
- A click on the cover or the title of a song opens its player.
- Alt+Tab shows a picture of minimized windows.
- Your own events count down in the pill, not only those from calendar links.
- The list of Wi-Fi networks has a button to look again.
- Every download comes with a checksum and a proof that it was built from the public code.

### Better

- The settings stay open next to other windows, so you can look something up while you change them.
- Login codes from notifications are not written to the disk, unless you keep one. Those that older versions kept there are removed.
- Notifications are read only while something shows them, and only when there are new ones.
- The bars of the player follow the music, also when it is quiet or plays on another output.
- Live wallpapers keep moving while a panel is open.
- Panels leave the disks and the power settings alone until something shows them, so they open faster.
- Search finds names with more accents without typing them, and knows more kinds of web addresses.
- Chinese, Japanese and Korean text is drawn inside the field while you compose it.
- Removing Smooth leaves nothing behind that it added elsewhere.
- The language no longer depends on your region. With Windows in English, Smooth is in English.

### Fixed

- The Start menu of Windows should no longer open together with ours. That happened with games like Counter-Strike 2, on a busy PC, and
  next to PowerToys. If it still does for you, tell us in which game.
- Start opens only when Win was pressed alone, not after a longer shortcut.
- The taskbar of Windows hides also when Smooth starts before it. A restart of Explorer is no longer held up, and icons in the background
  come back after it.
- With space reserved for the bar, windows end where it begins again.
- The bar stays while the menu of an icon in the background is open. Their menus open next to them, and a double click reaches them.
- Notifications of Windows make their sound again.
- Smooth joins WPA3 and older WPA networks, and keeps a saved network when joining fails.
- The brightness of a laptop screen is right on battery, and quick settings notice the charger and waking up.
- Previews of windows come back after the graphics driver was reset.
- A window closed in Alt+Tab no longer leaves a gap, and a last row that is not full stands in the middle.
- "Draw on it" opens the picture in newer versions of the Snipping Tool.
- Space on a button no longer types a space into the search field as well.
- Cleared notifications stay cleared.
- The pill names only programs that really use the microphone.
- The limits of Codex come from the newest session of the account you use.
- Events that repeat once a quarter, every two weeks or on extra dates show on the right days.
- Login codes that look like a year are found, and telephone numbers are not taken for one.
- The calculator reads 5,000 as five thousand, and a price is no longer taken for a time.
- A copy of more than 500 files is kept whole.
- "Run as administrator" keeps what a shortcut hands to its program.
- Steam games are in Start once, not twice.

More than fifty people made this version. For the languages, thank you @AlexBrin, @ltwpzhg3794-cmyk, @NikolaJyun, @giorno3247, @nazunamoe,
@networkchannel, @pavelsiller, @ardakrt, @aquirozdev, @DeadforKen, @miguepaintball, @VitorAf0nso, @luh3o, @recn1, @23xjzjdfqif123175,
@Carpethuret and @Taekominami! For everything else, thank you @4i8, @9050nasser, @AakashMutum, @adityasinha-4real, @akashsaladi,
@benoitzelsmann, @BlackSoul1337, @CJKaufman, @cremedebacuri, @Danielxpj, @daviddimi, @demacrook, @DizaDesire, @dxrk666, @fransobral,
@GOLDSTEALTH, @Hasher95, @Incognito391, @Istiak-ahamed, @lemon079, @lunar-me, @mirpri, @MMETehrani, @Normolo, @p4c1f1cu5, @pyrosensei,
@RevKM, @rudycelekli, @saltlake002, @ssh-gaurav, @uqruu8, @vijaydotin, @vladimirdeynichenko, @VoolFI71, @webtools-dotcom, @X1nDi, @Xiasts,
@yrCodem, @yuvrajsarvaiya505-lgtm, @damian5602, @melkor2193 and @brnmadalena, and everyone who wrote down what went wrong!

## 0.5.0

### New

- Icons of programs in the background can be pinned to the bar. Choose "Pin icons" in quick settings, or go to Settings → Bar → Tray
  icons.
- With a bar on every screen, each can show only the apps that have a window there. It is "Open apps" under Settings → Bar.
- Panels can float beside the bar, so nothing on it moves when they open. Turn on "Floating panels" under Settings → Bar.
- The preview of a player has buttons for previous, pause and next, and they reach that player and no other.
- The volume of each app is one click away: the arrow next to the volume in quick settings.
- The size of the app icons on the bar can be chosen, from 16 to 32 pixels.
- A middle click can close an app instead of opening a new window. There is a switch for it under Settings → Bar.
- The disk island can show how busy the disk is instead of the free space.
- The accent can be the one of Windows. That also follows programs with moving wallpapers when they set it.
- The brightness of a screen that shows HDR can be changed.

### Better

- Search finds files on all disks when Windows is set to index them.
- New programs show up in Start within seconds, and uninstalled ones leave it.
- A click on a notification opens what it is about when the program says where that is.
- The bar steps aside for more games, not only those from Steam.
- Another tab or another page of the settings changes only what is new, and the rest no longer blinks. Changing a colour or a size no
  longer takes you back to the top of the page.
- Icons in the notification area are sharp.
- A picture of the wallpaper stands in for the glass on Windows 10, and the icons there are no longer empty boxes. Smooth is still made
  for Windows 11.

### Fixed

- SourceTree and other programs that show their progress on the taskbar no longer crash at their start.
- Menus of icons in the background stay open, and the bar no longer covers their last entries.
- Pinned profiles of Chrome and Brave have their own icon, open, and keep their windows to themselves.
- The bar comes back over maximized windows that draw their own title bar.
- Programs that dim the screen or draw on it no longer make the bar go away.
- Alt+Tab goes to the previous window even when the pointer lies over another one.
- Turning off the bar on other screens no longer crashes Smooth when the settings are open on one of them.
- A laptop beside a bigger screen has its brightness back, and a screen that cannot be dimmed no longer dims another one.
- Events made in other time zones show at the right time. Events on weekdays stay away from the weekend, and those that give their length
  have one.
- "timer 1.5h" runs for an hour and a half, not for fifteen hours.
- A screenshot flies into the pill once, not twice.
- The preview of a colour stays in sight while you pick it.

Most of this was made by people who joined in since the last version. Thank you @yanexx01, @W4L0KI, @marotherwise, @ardakrt, @till-tus,
@AetherLapse, @usopp-sama, @VitorAf0nso, @desmonub, @juminai, @MihCWats, @samu-el, @Kukzze, @yrCodem, @uqruu8, @arex6240,
@Jnyananjan, @dlndaii, @n3vzery, @electr0x0 and everyone who wrote down what went wrong!

## 0.4.1

### Fixed

- Maximized windows end where the bar begins. The space for the bar was not kept before, so it covered their edge.
- Pinned programs like Steam and Proton VPN have their icon back, and open with a click.
- Icons of programs in the background stay in the list. Some of them, Proton VPN for one, were gone after a moment.
- Windows of programs that run as administrator come back when you click them on the bar.
- Pins keep the order they have on the Windows taskbar, also when some of the programs are open already.
- Smooth no longer closes right after its start on some versions of Windows when there are a few notifications.
- The bar no longer waits for the Windows taskbar to answer. That could make it hang, most of all on older versions of Windows 11.
- Events that repeat every month show all their dates, and "the second Tuesday" or "the last working day" are understood.

### Better

- Win+B goes to the icons of programs in the background. The arrow keys move between them, and Shift+F10 or the menu key opens their
  menu.

Most of this comes from people who found the cause or sent the fix. Thank you @sakazux, @sh-ayu, @pyrosensei, @pabloescobar-reborn,
@sivasaiboggu and @MortezaFp!

## 0.4.0

### New

- Win+V opens what you copied: texts, links, colours, files, and pictures large enough to see. Type to search, and Enter puts it
  right where you were typing. What you need often can be kept for good.
- A screenshot flies into the pill and waits there for a few seconds. Drag it into a chat or a folder, or point at it for a closer
  look and draw on it. It goes away by itself and stays in the list. If you would rather not see it, there is a switch under
  *Settings → Notifications*.
- Everything in the list can be dragged out into any program.

### Better

- The bar no longer comes out over a game or a video in full screen when the pointer gets to the edge of the screen.

## 0.3.1

### Better

- A program started from Start, from search or from the bar has the keyboard at once. Before, you often had to click into it first,
  most of all with browsers.

## 0.3.0

### New

- The menu of an app in Start and in search opens the location of its file, and uninstalls it after a question. Apps from the Store
  also have a way to their settings there.
- The menu of an app on the bar opens the location of its file too.

### Better

- Menus over a panel are frosted, so that the text under them no longer shines through.

## 0.2.0

The first version to download, and the first that can replace itself with the next one.

### New

- Smooth looks for new versions. The pill says when there is one, a click shows what is new, and one more click brings it. If the
  new version does not start, the old one takes its place again.
- Windows can be moved by dragging their preview out of the bar, also to another screen.
- The agents of T3 Code can speak up in the pill when they need an answer. It is off until you switch it on under Notifications.
- Apps found by searching can be pinned to Start.

### Better

- Alt+Tab lays windows out wider than tall, so two or three of them are next to each other.
- A bar that hides comes back faster, and spreads out from where the pointer is.
- AI limits take less room: small rings on the bar, everything else after a click.
