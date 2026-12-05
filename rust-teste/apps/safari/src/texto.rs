//! Os textos do Safari: o original em inglês e as traduções nos idiomas do Ajustes (comum::idioma), numa tabela
//! própria do app (não mexe nos idioma_*.inc que os outros apps dividem).
//! Ordem das colunas: pt, es, fr, de, it, ja, zh, ko, ru, pl, tr, vi.

use comum::idioma;

type L = (&'static str, [&'static str; 12]);

#[rustfmt::skip]
const T: &[L] = &[
("File", ["Arquivo","Archivo","Fichier","Ablage","File","ファイル","文件","파일","Файл","Plik","Dosya","Tệp"]),
("Edit", ["Editar","Edición","Édition","Bearbeiten","Modifica","編集","编辑","편집","Правка","Edycja","Düzen","Sửa"]),
("View", ["Visualizar","Visualización","Présentation","Darstellung","Vista","表示","显示","보기","Вид","Widok","Görüntü","Xem"]),
("History", ["Histórico","Historial","Historique","Verlauf","Cronologia","履歴","历史记录","방문 기록","История","Historia","Geçmiş","Lịch sử"]),
("Bookmarks", ["Favoritos","Marcadores","Signets","Lesezeichen","Segnalibri","ブックマーク","书签","책갈피","Закладки","Zakładki","Yer İmleri","Dấu trang"]),
("Window", ["Janela","Ventana","Fenêtre","Fenster","Finestra","ウインドウ","窗口","윈도우","Окно","Okno","Pencere","Cửa sổ"]),
("Help", ["Ajuda","Ayuda","Aide","Hilfe","Aiuto","ヘルプ","帮助","도움말","Справка","Pomoc","Yardım","Trợ giúp"]),
("New Window", ["Nova Janela","Nueva ventana","Nouvelle fenêtre","Neues Fenster","Nuova finestra","新規ウインドウ","新建窗口","새로운 윈도우","Новое окно","Nowe okno","Yeni Pencere","Cửa sổ mới"]),
("New Private Window", ["Nova Janela Privada","Nueva ventana privada","Nouvelle fenêtre privée","Neues privates Fenster","Nuova finestra privata","新規プライベートウインドウ","新建无痕浏览窗口","새로운 개인 정보 보호 윈도우","Новое частное окно","Nowe okno prywatne","Yeni Özel Pencere","Cửa sổ riêng tư mới"]),
("New Tab", ["Nova Aba","Nueva pestaña","Nouvel onglet","Neuer Tab","Nuovo pannello","新規タブ","新建标签页","새로운 탭","Новая вкладка","Nowa karta","Yeni Sekme","Tab mới"]),
("Open File…", ["Abrir Arquivo…","Abrir archivo…","Ouvrir le fichier…","Datei öffnen …","Apri file…","ファイルを開く…","打开文件…","파일 열기…","Открыть файл…","Otwórz plik…","Dosya Aç…","Mở tệp…"]),
("Open Location…", ["Abrir Local…","Abrir ubicación…","Ouvrir l’adresse…","Adresse öffnen …","Apri posizione…","場所を開く…","打开位置…","위치 열기…","Открыть адрес…","Otwórz adres…","Konum Aç…","Mở vị trí…"]),
("Close Window", ["Fechar Janela","Cerrar ventana","Fermer la fenêtre","Fenster schließen","Chiudi finestra","ウインドウを閉じる","关闭窗口","윈도우 닫기","Закрыть окно","Zamknij okno","Pencereyi Kapat","Đóng cửa sổ"]),
("Close Tab", ["Fechar Aba","Cerrar pestaña","Fermer l’onglet","Tab schließen","Chiudi pannello","タブを閉じる","关闭标签页","탭 닫기","Закрыть вкладку","Zamknij kartę","Sekmeyi Kapat","Đóng tab"]),
("Close Other Tabs", ["Fechar Outras Abas","Cerrar las demás pestañas","Fermer les autres onglets","Andere Tabs schließen","Chiudi gli altri pannelli","ほかのタブを閉じる","关闭其他标签页","다른 탭 닫기","Закрыть другие вкладки","Zamknij inne karty","Diğer Sekmeleri Kapat","Đóng các tab khác"]),
("Reopen Last Closed Tab", ["Reabrir Última Aba Fechada","Reabrir última pestaña cerrada","Rouvrir le dernier onglet fermé","Zuletzt geschlossenen Tab erneut öffnen","Riapri l’ultimo pannello chiuso","最後に閉じたタブを開き直す","重新打开上次关闭的标签页","마지막으로 닫은 탭 다시 열기","Открыть последнюю закрытую вкладку","Otwórz ponownie ostatnią zamkniętą kartę","Son Kapatılan Sekmeyi Yeniden Aç","Mở lại tab vừa đóng"]),
("Share…", ["Compartilhar…","Compartir…","Partager…","Teilen …","Condividi…","共有…","共享…","공유…","Поделиться…","Udostępnij…","Paylaş…","Chia sẻ…"]),
("Print…", ["Imprimir…","Imprimir…","Imprimer…","Drucken …","Stampa…","プリント…","打印…","프린트…","Напечатать…","Drukuj…","Yazdır…","In…"]),
("Undo", ["Desfazer","Deshacer","Annuler","Widerrufen","Annulla","取り消す","撤销","실행 취소","Отменить","Cofnij","Geri Al","Hoàn tác"]),
("Redo", ["Refazer","Rehacer","Rétablir","Wiederholen","Ripeti","やり直す","重做","실행 복귀","Повторить","Przywróć","Yinele","Làm lại"]),
("Cut", ["Recortar","Cortar","Couper","Ausschneiden","Taglia","カット","剪切","오려두기","Вырезать","Wytnij","Kes","Cắt"]),
("Copy", ["Copiar","Copiar","Copier","Kopieren","Copia","コピー","拷贝","복사하기","Скопировать","Kopiuj","Kopyala","Sao chép"]),
("Paste", ["Colar","Pegar","Coller","Einsetzen","Incolla","ペースト","粘贴","붙여넣기","Вставить","Wklej","Yapıştır","Dán"]),
("Select All", ["Selecionar Tudo","Seleccionar todo","Tout sélectionner","Alles auswählen","Seleziona tutto","すべてを選択","全选","모두 선택","Выбрать все","Zaznacz wszystko","Tümünü Seç","Chọn tất cả"]),
("Find…", ["Buscar…","Buscar…","Rechercher…","Suchen …","Trova…","検索…","查找…","찾기…","Найти…","Znajdź…","Bul…","Tìm…"]),
("Find Next", ["Buscar Próximo","Buscar siguiente","Rechercher le suivant","Weitersuchen (vorwärts)","Trova successivo","次を検索","查找下一个","다음 찾기","Найти далее","Znajdź następny","Sonrakini Bul","Tìm tiếp"]),
("Find Previous", ["Buscar Anterior","Buscar anterior","Rechercher le précédent","Weitersuchen (rückwärts)","Trova precedente","前を検索","查找上一个","이전 찾기","Найти ранее","Znajdź poprzedni","Öncekini Bul","Tìm trước"]),
("Use Compact Tab Layout", ["Usar Layout Compacto de Abas","Usar disposición compacta","Utiliser la disposition compacte","Kompaktes Tab-Layout verwenden","Usa layout pannelli compatto","コンパクトなタブレイアウトを使用","使用紧凑标签页布局","간결한 탭 레이아웃 사용","Компактный вид вкладок","Użyj kompaktowego układu kart","Kompakt Sekme Yerleşimini Kullan","Dùng bố cục tab thu gọn"]),
("Use Separate Tab Layout", ["Usar Layout Separado de Abas","Usar disposición separada","Utiliser la disposition séparée","Separates Tab-Layout verwenden","Usa layout pannelli separato","分離したタブレイアウトを使用","使用分离标签页布局","분리된 탭 레이아웃 사용","Отдельная панель вкладок","Użyj oddzielnego układu kart","Ayrı Sekme Yerleşimini Kullan","Dùng bố cục tab tách riêng"]),
("Always Show Tab Bar", ["Sempre Mostrar Barra de Abas","Mostrar siempre la barra de pestañas","Toujours afficher la barre d’onglets","Tableiste immer einblenden","Mostra sempre la barra dei pannelli","タブバーを常に表示","始终显示标签页栏","탭 막대 항상 보기","Всегда показывать панель вкладок","Zawsze pokazuj pasek kart","Sekme Çubuğunu Her Zaman Göster","Luôn hiện thanh tab"]),
("Hide Tab Bar", ["Ocultar Barra de Abas","Ocultar barra de pestañas","Masquer la barre d’onglets","Tableiste ausblenden","Nascondi barra dei pannelli","タブバーを非表示","隐藏标签页栏","탭 막대 가리기","Скрыть панель вкладок","Ukryj pasek kart","Sekme Çubuğunu Gizle","Ẩn thanh tab"]),
("Show Favorites Bar", ["Mostrar Barra de Favoritos","Mostrar barra de favoritos","Afficher la barre des favoris","Favoritenleiste einblenden","Mostra barra Preferiti","お気に入りバーを表示","显示个人收藏栏","즐겨찾기 막대 보기","Показать панель избранного","Pokaż pasek ulubionych","Sık Kullanılanlar Çubuğunu Göster","Hiện thanh mục ưa thích"]),
("Hide Favorites Bar", ["Ocultar Barra de Favoritos","Ocultar barra de favoritos","Masquer la barre des favoris","Favoritenleiste ausblenden","Nascondi barra Preferiti","お気に入りバーを非表示","隐藏个人收藏栏","즐겨찾기 막대 가리기","Скрыть панель избранного","Ukryj pasek ulubionych","Sık Kullanılanlar Çubuğunu Gizle","Ẩn thanh mục ưa thích"]),
("Show Sidebar", ["Mostrar Barra Lateral","Mostrar barra lateral","Afficher la barre latérale","Seitenleiste einblenden","Mostra barra laterale","サイドバーを表示","显示边栏","사이드바 보기","Показать боковое меню","Pokaż pasek boczny","Kenar Çubuğunu Göster","Hiện thanh bên"]),
("Hide Sidebar", ["Ocultar Barra Lateral","Ocultar barra lateral","Masquer la barre latérale","Seitenleiste ausblenden","Nascondi barra laterale","サイドバーを非表示","隐藏边栏","사이드바 가리기","Скрыть боковое меню","Ukryj pasek boczny","Kenar Çubuğunu Gizle","Ẩn thanh bên"]),
("Show Tab Overview", ["Mostrar Visão Geral das Abas","Mostrar vista general de pestañas","Afficher l’aperçu des onglets","Tab-Übersicht einblenden","Mostra panoramica pannelli","タブの概要を表示","显示标签页概览","탭 개요 보기","Показать обзор вкладок","Pokaż przegląd kart","Sekmelere Genel Bakışı Göster","Hiện tổng quan tab"]),
("Show Downloads", ["Mostrar Downloads","Mostrar descargas","Afficher les téléchargements","Downloads einblenden","Mostra download","ダウンロードを表示","显示下载","다운로드 보기","Показать загрузки","Pokaż pobrane","İndirilenleri Göster","Hiện mục tải về"]),
("Stop", ["Parar","Detener","Arrêter","Stoppen","Interrompi","停止","停止","중단","Остановить","Zatrzymaj","Durdur","Dừng"]),
("Reload Page", ["Recarregar Página","Volver a cargar página","Recharger la page","Seite neu laden","Ricarica pagina","ページを再読み込み","重新载入页面","페이지 다시 로드","Обновить страницу","Załaduj ponownie stronę","Sayfayı Yeniden Yükle","Tải lại trang"]),
("Show Reader", ["Mostrar Leitor","Mostrar lector","Afficher le lecteur","Reader einblenden","Mostra Reader","リーダーを表示","显示阅读器","읽기 도구 보기","Показать Reader","Pokaż Czytnik","Okuyucu’yu Göster","Hiện trình đọc"]),
("Hide Reader", ["Ocultar Leitor","Ocultar lector","Masquer le lecteur","Reader ausblenden","Nascondi Reader","リーダーを非表示","隐藏阅读器","읽기 도구 가리기","Скрыть Reader","Ukryj Czytnik","Okuyucu’yu Gizle","Ẩn trình đọc"]),
("Actual Size", ["Tamanho Real","Tamaño real","Taille réelle","Originalgröße","Dimensioni reali","実際のサイズ","实际大小","실제 크기","Фактический размер","Rzeczywisty rozmiar","Gerçek Boyut","Kích thước thực"]),
("Zoom In", ["Ampliar","Ampliar","Zoom avant","Vergrößern","Ingrandisci","拡大","放大","확대","Увеличить","Powiększ","Yakınlaştır","Phóng to"]),
("Zoom Out", ["Reduzir","Reducir","Zoom arrière","Verkleinern","Riduci","縮小","缩小","축소","Уменьшить","Pomniejsz","Uzaklaştır","Thu nhỏ"]),
("Zoom", ["Zoom","Zoom","Zoom","Zoom","Zoom","ズーム","缩放","확대/축소","Масштаб","Powiększenie","Büyütme","Thu phóng"]),
("Show Page Source", ["Mostrar Código-Fonte da Página","Mostrar código fuente","Afficher le code source","Seitenquelltext einblenden","Mostra sorgente pagina","ページのソースを表示","显示页面源代码","페이지 소스 보기","Показать код страницы","Pokaż źródło strony","Sayfa Kaynağını Göster","Hiện mã nguồn trang"]),
("Enter Full Screen", ["Entrar em Tela Cheia","Pantalla completa","Passer en plein écran","Vollbild ein","Attiva modalità a tutto schermo","フルスクリーンにする","进入全屏幕","전체 화면 시작","Войти в полноэкранный режим","Włącz pełny ekran","Tam Ekrana Gir","Vào toàn màn hình"]),
("Back", ["Voltar","Atrás","Précédent","Zurück","Indietro","戻る","后退","뒤로","Назад","Wstecz","Geri","Quay lại"]),
("Forward", ["Avançar","Adelante","Suivant","Vorwärts","Avanti","進む","前进","앞으로","Вперед","Dalej","İleri","Tiếp"]),
("Home", ["Início","Inicio","Accueil","Startseite","Home","ホーム","主页","홈","Домой","Strona główna","Ana Sayfa","Trang chủ"]),
("Show All History", ["Mostrar Todo o Histórico","Mostrar todo el historial","Afficher tout l’historique","Gesamten Verlauf einblenden","Mostra tutta la cronologia","すべての履歴を表示","显示所有历史记录","전체 방문 기록 보기","Показать всю историю","Pokaż całą historię","Tüm Geçmişi Göster","Hiện toàn bộ lịch sử"]),
("Clear History…", ["Limpar Histórico…","Borrar historial…","Effacer l’historique…","Verlauf löschen …","Cancella cronologia…","履歴を消去…","清除历史记录…","방문 기록 지우기…","Очистить историю…","Wymaż historię…","Geçmişi Temizle…","Xóa lịch sử…"]),
("Clear all history? This also removes cookies and other website data.", ["Limpar todo o histórico? Isso também remove os cookies e outros dados dos sites.","¿Borrar todo el historial? También se eliminarán las cookies y otros datos de sitios web.","Effacer tout l’historique ? Les cookies et les autres données de sites web seront aussi supprimés.","Gesamten Verlauf löschen? Dabei werden auch Cookies und andere Websitedaten entfernt.","Cancellare tutta la cronologia? Verranno rimossi anche i cookie e gli altri dati dei siti web.","すべての履歴を消去しますか? Cookieとその他のWebサイトデータも削除されます。","要清除所有历史记录吗？这也会移除 Cookie 和其他网站数据。","모든 방문 기록을 지우시겠습니까? 쿠키 및 기타 웹 사이트 데이터도 제거됩니다.","Очистить всю историю? Также будут удалены файлы cookie и другие данные веб-сайтов.","Wymazać całą historię? Zostaną też usunięte ciasteczka i inne dane witryn.","Tüm geçmiş temizlensin mi? Bu işlem çerezleri ve diğer web sitesi verilerini de siler.","Xóa toàn bộ lịch sử? Thao tác này cũng xóa cookie và dữ liệu trang web khác."]),
("Show Bookmarks", ["Mostrar Favoritos","Mostrar marcadores","Afficher les signets","Lesezeichen einblenden","Mostra segnalibri","ブックマークを表示","显示书签","책갈피 보기","Показать закладки","Pokaż zakładki","Yer İmlerini Göster","Hiện dấu trang"]),
("Show Reading List", ["Mostrar Lista de Leitura","Mostrar lista de lectura","Afficher la liste de lecture","Leseliste einblenden","Mostra Elenco lettura","リーディングリストを表示","显示阅读列表","읽기 목록 보기","Показать список для чтения","Pokaż listę Czytelnia","Okuma Listesini Göster","Hiện danh sách đọc"]),
("Add Bookmark…", ["Adicionar Favorito…","Añadir marcador…","Ajouter un signet…","Lesezeichen hinzufügen …","Aggiungi segnalibro…","ブックマークに追加…","添加书签…","책갈피 추가…","Добавить закладку…","Dodaj zakładkę…","Yer İmi Ekle…","Thêm dấu trang…"]),
("Add Bookmark", ["Adicionar Favorito","Añadir marcador","Ajouter un signet","Lesezeichen hinzufügen","Aggiungi segnalibro","ブックマークに追加","添加书签","책갈피 추가","Добавить закладку","Dodaj zakładkę","Yer İmi Ekle","Thêm dấu trang"]),
("Add to Reading List", ["Adicionar à Lista de Leitura","Añadir a la lista de lectura","Ajouter à la liste de lecture","Zur Leseliste hinzufügen","Aggiungi a Elenco lettura","リーディングリストに追加","添加到阅读列表","읽기 목록에 추가","Добавить в список для чтения","Dodaj do listy Czytelnia","Okuma Listesine Ekle","Thêm vào danh sách đọc"]),
("Show Previous Tab", ["Mostrar Aba Anterior","Mostrar pestaña anterior","Afficher l’onglet précédent","Vorherigen Tab einblenden","Mostra pannello precedente","前のタブを表示","显示上一个标签页","이전 탭 보기","Показать предыдущую вкладку","Pokaż poprzednią kartę","Önceki Sekmeyi Göster","Hiện tab trước"]),
("Show Next Tab", ["Mostrar Próxima Aba","Mostrar pestaña siguiente","Afficher l’onglet suivant","Nächsten Tab einblenden","Mostra pannello successivo","次のタブを表示","显示下一个标签页","다음 탭 보기","Показать следующую вкладку","Pokaż następną kartę","Sonraki Sekmeyi Göster","Hiện tab sau"]),
("Start Page", ["Página Inicial","Página de inicio","Page d’accueil","Startseite","Pagina iniziale","スタートページ","起始页","시작 페이지","Начальная страница","Strona startowa","Başlangıç Sayfası","Trang bắt đầu"]),
("Safari Help", ["Ajuda do Safari","Ayuda de Safari","Aide Safari","Safari-Hilfe","Aiuto Safari","Safariヘルプ","Safari 帮助","Safari 도움말","Справка Safari","Pomoc Safari","Safari Yardımı","Trợ giúp Safari"]),
("Settings…", ["Ajustes…","Ajustes…","Réglages…","Einstellungen …","Impostazioni…","設定…","设置…","설정…","Настройки…","Ustawienia…","Ayarlar…","Cài đặt…"]),
("Set Safari as Default Browser", ["Definir o Safari como Navegador Padrão","Definir Safari como navegador por omisión","Définir Safari comme navigateur par défaut","Safari als Standardbrowser festlegen","Imposta Safari come browser di default","Safariをデフォルトのブラウザにする","将 Safari 设为默认浏览器","Safari를 기본 브라우저로 설정","Сделать Safari браузером по умолчанию","Ustaw Safari jako domyślną przeglądarkę","Safari’yi Varsayılan Tarayıcı Yap","Đặt Safari làm trình duyệt mặc định"]),
("Search or enter website name", ["Buscar ou digitar o nome do site","Buscar o introducir nombre del sitio web","Rechercher ou saisir le nom du site","Suchbegriff oder Websitename eingeben","Cerca o inserisci il nome del sito web","検索/Webサイト名を入力","搜索或输入网站名称","검색 또는 웹 사이트 이름 입력","Поиск или имя веб-сайта","Szukaj lub wpisz nazwę witryny","Arayın veya web sitesi adını girin","Tìm kiếm hoặc nhập tên trang web"]),
("Private", ["Privada","Privada","Privée","Privat","Privata","プライベート","无痕浏览","개인 정보 보호","Частный доступ","Prywatne","Özel","Riêng tư"]),
("Not Secure", ["Não Seguro","No segura","Non sécurisé","Nicht sicher","Non sicuro","安全ではありません","不安全","안전하지 않음","Небезопасно","Niezabezpieczona","Güvenli Değil","Không bảo mật"]),
("Done", ["OK","OK","OK","Fertig","Fine","完了","完成","완료","Готово","Gotowe","Bitti","Xong"]),
("Not Found", ["Não Encontrado","No encontrado","Introuvable","Nicht gefunden","Non trovato","見つかりません","未找到","찾을 수 없음","Не найдено","Nie znaleziono","Bulunamadı","Không tìm thấy"]),
("of", ["de","de","sur","von","di","/","/","/","из","z","/","trên"]),
("1 Tab", ["1 Aba","1 pestaña","1 onglet","1 Tab","1 pannello","1個のタブ","1 个标签页","탭 1개","1 вкладка","1 karta","1 Sekme","1 tab"]),
("Tabs", ["Abas","Pestañas","Onglets","Tabs","Pannelli","タブ","标签页","탭","Вкладки","Karty","Sekme","Tab"]),
("Reading List", ["Lista de Leitura","Lista de lectura","Liste de lecture","Leseliste","Elenco lettura","リーディングリスト","阅读列表","읽기 목록","Список для чтения","Czytelnia","Okuma Listesi","Danh sách đọc"]),
("No Items", ["Nenhum Item","Ningún ítem","Aucun élément","Keine Objekte","Nessun elemento","項目なし","无项目","항목 없음","Нет объектов","Brak rzeczy","Öğe Yok","Không có mục"]),
("Favorites", ["Favoritos","Favoritos","Favoris","Favoriten","Preferiti","よく使う項目","个人收藏","즐겨찾기","Избранное","Ulubione","Sık Kullanılanlar","Mục ưa thích"]),
("Frequently Visited", ["Visitados com Frequência","Visitados con frecuencia","Sites fréquemment consultés","Häufig besucht","Visitati di frequente","よく閲覧するサイト","经常访问","자주 방문한 사이트","Часто посещаемые","Często odwiedzane","Sık Ziyaret Edilenler","Thường xuyên truy cập"]),
("Privacy Report", ["Relatório de Privacidade","Informe de privacidad","Rapport de confidentialité","Datenschutzbericht","Resoconto privacy","プライバシーレポート","隐私报告","개인 정보 보호 리포트","Отчет о конфиденциальности","Raport prywatności","Gizlilik Raporu","Báo cáo quyền riêng tư"]),
("Safari has not prevented any trackers from profiling you in the last 30 days.", ["Nos últimos 30 dias, o Safari não precisou impedir nenhum rastreador de traçar seu perfil.","En los últimos 30 días, Safari no ha tenido que impedir que ningún rastreador te perfilara.","Au cours des 30 derniers jours, Safari n’a empêché aucun traqueur de vous profiler.","In den letzten 30 Tagen musste Safari keinen Tracker daran hindern, ein Profil von dir zu erstellen.","Negli ultimi 30 giorni Safari non ha dovuto impedire ad alcun tracker di profilarti.","過去30日間、Safariがプロファイリングを阻止したトラッカーはありません。","在过去 30 天内，Safari 没有阻止任何跟踪器对你进行画像分析。","지난 30일 동안 Safari가 사용자의 프로필을 만들지 못하도록 차단한 추적기가 없습니다.","За последние 30 дней Safari не пришлось блокировать трекеры, составляющие ваш профиль.","W ciągu ostatnich 30 dni Safari nie musiało blokować żadnych skryptów śledzących.","Son 30 günde Safari’nin profilinizi çıkarmasını engellediği bir izleyici olmadı.","Trong 30 ngày qua, Safari không phải ngăn trình theo dõi nào lập hồ sơ về bạn."]),
("In the last 30 days, Safari has prevented", ["Nos últimos 30 dias, o Safari impediu","En los últimos 30 días, Safari ha impedido que","Au cours des 30 derniers jours, Safari a empêché","In den letzten 30 Tagen hat Safari","Negli ultimi 30 giorni Safari ha impedito a","過去30日間にSafariがブロックしたトラッカー:","在过去 30 天内，Safari 阻止了","지난 30일 동안 Safari가 차단한 추적기:","За последние 30 дней Safari заблокировал","W ciągu ostatnich 30 dni Safari zablokowało","Son 30 günde Safari,","Trong 30 ngày qua, Safari đã ngăn"]),
("trackers from profiling you.", ["rastreadores de traçar seu perfil.","rastreadores te perfilaran.","traqueurs de vous profiler.","Tracker daran gehindert, ein Profil von dir zu erstellen.","tracker di profilarti.","件","个跟踪器对你进行画像分析。","개","трекеров, составлявших ваш профиль.","skryptów śledzących.","izleyicinin profilinizi çıkarmasını engelledi.","trình theo dõi lập hồ sơ về bạn."]),
("websites contacted trackers", ["sites contataram rastreadores","sitios web contactaron con rastreadores","sites ont contacté des traqueurs","Websites haben Tracker kontaktiert","siti web hanno contattato tracker","件のWebサイトがトラッカーと通信","个网站联系了跟踪器","개의 웹 사이트가 추적기에 연결함","веб-сайтов обращались к трекерам","witryn kontaktowało się ze skryptami śledzącymi","web sitesi izleyicilerle iletişim kurdu","trang web đã liên hệ trình theo dõi"]),
("Most contacted:", ["Mais contatado:","Más contactado:","Le plus contacté :","Am häufigsten kontaktiert:","Più contattato:","最も多く通信:","联系最多：","가장 많이 연결됨:","Чаще всего:","Najczęściej:","En çok iletişim kurulan:","Liên hệ nhiều nhất:"]),
("Private Browsing", ["Navegação Privada","Navegación privada","Navigation privée","Privates Surfen","Navigazione privata","プライベートブラウズ","无痕浏览","개인 정보 보호 브라우징","Частный доступ","Przeglądanie prywatne","Özel Dolaşma","Duyệt web riêng tư"]),
("Safari won't remember the pages you visit, your search history or your AutoFill information after you close this window.", ["O Safari não lembrará as páginas visitadas, o histórico de buscas nem as informações de Preenchimento Automático depois que você fechar esta janela.","Safari no recordará las páginas que visites, tu historial de búsqueda ni tu información de Autorrelleno cuando cierres esta ventana.","Safari ne mémorisera pas les pages consultées, l’historique de recherche ni les informations de remplissage automatique après la fermeture de cette fenêtre.","Safari merkt sich nach dem Schließen dieses Fensters weder die besuchten Seiten noch den Suchverlauf oder deine Daten für das automatische Ausfüllen.","Dopo la chiusura di questa finestra, Safari non ricorderà le pagine visitate, la cronologia delle ricerche e le informazioni di Riempimento automatico.","このウインドウを閉じると、Safariは閲覧したページ、検索履歴、自動入力情報を記憶しません。","关闭此窗口后，Safari 不会记住你访问的页面、搜索历史记录或自动填充信息。","이 윈도우를 닫으면 Safari가 방문한 페이지, 검색 기록 또는 자동 완성 정보를 기억하지 않습니다.","После закрытия этого окна Safari не запомнит посещенные страницы, историю поиска и данные автозаполнения.","Po zamknięciu tego okna Safari nie zapamięta odwiedzonych stron, historii wyszukiwania ani danych autouzupełniania.","Bu pencereyi kapattıktan sonra Safari, ziyaret ettiğiniz sayfaları, arama geçmişinizi veya Otomatik Doldur bilgilerinizi hatırlamaz.","Safari sẽ không nhớ các trang bạn đã truy cập, lịch sử tìm kiếm hoặc thông tin Tự động điền sau khi bạn đóng cửa sổ này."]),
("Search Tabs", ["Buscar nas Abas","Buscar pestañas","Rechercher dans les onglets","Tabs durchsuchen","Cerca nei pannelli","タブを検索","搜索标签页","탭 검색","Поиск во вкладках","Szukaj w kartach","Sekmelerde Ara","Tìm kiếm tab"]),
("Safari Settings", ["Ajustes do Safari","Ajustes de Safari","Réglages de Safari","Safari-Einstellungen","Impostazioni di Safari","Safariの設定","Safari 设置","Safari 설정","Настройки Safari","Ustawienia Safari","Safari Ayarları","Cài đặt Safari"]),
("Safari Settings…", ["Ajustes do Safari…","Ajustes de Safari…","Réglages de Safari…","Safari-Einstellungen …","Impostazioni di Safari…","Safariの設定…","Safari 设置…","Safari 설정…","Настройки Safari…","Ustawienia Safari…","Safari Ayarları…","Cài đặt Safari…"]),
("General", ["Geral","General","Général","Allgemein","Generali","一般","通用","일반","Основные","Ogólne","Genel","Chung"]),
("Safari is your default web browser.", ["O Safari é o seu navegador padrão.","Safari es tu navegador web por omisión.","Safari est votre navigateur par défaut.","Safari ist dein Standardwebbrowser.","Safari è il tuo browser di default.","Safariはデフォルトのブラウザです。","Safari 是你的默认网页浏览器。","Safari가 기본 웹 브라우저입니다.","Safari — ваш браузер по умолчанию.","Safari jest domyślną przeglądarką.","Safari varsayılan web tarayıcınız.","Safari là trình duyệt web mặc định của bạn."]),
("Safari is not your default web browser.", ["O Safari não é o seu navegador padrão.","Safari no es tu navegador web por omisión.","Safari n’est pas votre navigateur par défaut.","Safari ist nicht dein Standardwebbrowser.","Safari non è il tuo browser di default.","Safariはデフォルトのブラウザではありません。","Safari 不是你的默认网页浏览器。","Safari가 기본 웹 브라우저가 아닙니다.","Safari — не браузер по умолчанию.","Safari nie jest domyślną przeglądarką.","Safari varsayılan web tarayıcınız değil.","Safari không phải trình duyệt web mặc định của bạn."]),
("Set Default…", ["Definir como Padrão…","Establecer por omisión…","Définir par défaut…","Als Standard …","Imposta come default…","デフォルトに設定…","设为默认…","기본으로 설정…","По умолчанию…","Ustaw jako domyślną…","Varsayılan Yap…","Đặt làm mặc định…"]),
("Search engine", ["Buscador","Motor de búsqueda","Moteur de recherche","Suchmaschine","Motore di ricerca","検索エンジン","搜索引擎","검색 엔진","Поисковая система","Wyszukiwarka","Arama motoru","Công cụ tìm kiếm"]),
("Profile", ["Perfil","Perfil","Profil","Profil","Profilo","プロファイル","描述文件","프로필","Профиль","Profil","Profil","Hồ sơ"]),
("New Profile…", ["Novo Perfil…","Nuevo perfil…","Nouveau profil…","Neues Profil …","Nuovo profilo…","新規プロファイル…","新建描述文件…","새로운 프로필…","Новый профиль…","Nowy profil…","Yeni Profil…","Hồ sơ mới…"]),
("Tab layout", ["Layout das abas","Disposición de pestañas","Disposition des onglets","Tab-Layout","Layout pannelli","タブのレイアウト","标签页布局","탭 레이아웃","Расположение вкладок","Układ kart","Sekme yerleşimi","Bố cục tab"]),
("Compact", ["Compacto","Compacta","Compacte","Kompakt","Compatto","コンパクト","紧凑","간결하게","Компактно","Kompaktowy","Kompakt","Thu gọn"]),
("Separate", ["Separado","Separada","Séparée","Separat","Separato","分離","分离","분리","Отдельно","Oddzielny","Ayrı","Tách riêng"]),
("Always show tab bar", ["Sempre mostrar a barra de abas","Mostrar siempre la barra de pestañas","Toujours afficher la barre d’onglets","Tableiste immer einblenden","Mostra sempre la barra dei pannelli","タブバーを常に表示","始终显示标签页栏","탭 막대 항상 보기","Всегда показывать панель вкладок","Zawsze pokazuj pasek kart","Sekme çubuğunu her zaman göster","Luôn hiện thanh tab"]),
("Show color in tab bar", ["Mostrar cor na barra de abas","Mostrar color en la barra de pestañas","Afficher la couleur dans la barre d’onglets","Farbe in Tableiste anzeigen","Mostra colore nella barra dei pannelli","タブバーにカラーを表示","在标签页栏中显示颜色","탭 막대에 색상 보기","Показывать цвет в панели вкладок","Pokazuj kolor na pasku kart","Sekme çubuğunda rengi göster","Hiện màu trong thanh tab"]),
("Privacy", ["Privacidade","Privacidad","Confidentialité","Datenschutz","Privacy","プライバシー","隐私","개인 정보 보호","Конфиденциальность","Prywatność","Gizlilik","Quyền riêng tư"]),
("Prevent cross-site tracking", ["Impedir rastreamento entre sites","Impedir seguimiento entre sitios","Empêcher le suivi intersite","Websiteübergreifendes Tracking verhindern","Impedisci tracciamento su più siti","サイト越えトラッキングを防ぐ","阻止跨站跟踪","크로스 사이트 추적 방지","Предотвращать перекрестное отслеживание","Zapobiegaj śledzeniu między witrynami","Siteler arası izlemeyi engelle","Ngăn theo dõi chéo trang web"]),
("Clear History and Website Data", ["Limpar histórico e dados dos sites","Borrar historial y datos de sitios web","Effacer historique et données de sites","Verlauf und Websitedaten löschen","Cancella cronologia e dati siti web","履歴とWebサイトデータを消去","清除历史记录和网站数据","방문 기록 및 웹 사이트 데이터 지우기","Очистить историю и данные сайтов","Wymaż historię i dane witryn","Geçmişi ve Web Sitesi Verilerini Temizle","Xóa lịch sử và dữ liệu trang web"]),
("No History", ["Nenhum Histórico","Sin historial","Aucun historique","Kein Verlauf","Nessuna cronologia","履歴なし","无历史记录","방문 기록 없음","Нет истории","Brak historii","Geçmiş Yok","Không có lịch sử"]),
("Today", ["Hoje","Hoy","Aujourd’hui","Heute","Oggi","今日","今天","오늘","Сегодня","Dzisiaj","Bugün","Hôm nay"]),
("Yesterday", ["Ontem","Ayer","Hier","Gestern","Ieri","昨日","昨天","어제","Вчера","Wczoraj","Dün","Hôm qua"]),
("Show Highlights", ["Mostrar Destaques","Mostrar resúmenes","Afficher les points clés","Highlights einblenden","Mostra Evidenziazioni","ハイライトを表示","显示要点","하이라이트 보기","Показать главное","Pokaż wyróżnienia","Öne Çıkanları Göster","Hiện điểm nổi bật"]),
("Highlights", ["Destaques","Resúmenes","Points clés","Highlights","Evidenziazioni","ハイライト","要点","하이라이트","Главное","Wyróżnienia","Öne Çıkanlar","Điểm nổi bật"]),
("No highlights on this page.", ["Nenhum destaque nesta página.","Esta página no tiene resúmenes.","Aucun point clé sur cette page.","Keine Highlights auf dieser Seite.","Nessuna evidenziazione in questa pagina.","このページにハイライトはありません。","此页面没有要点。","이 페이지에 하이라이트가 없습니다.","На этой странице нет главного.","Brak wyróżnień na tej stronie.","Bu sayfada öne çıkan yok.","Trang này không có điểm nổi bật."]),
("Hide Distracting Items…", ["Ocultar Itens que Distraem…","Ocultar elementos que distraen…","Masquer les éléments gênants…","Störende Objekte ausblenden …","Nascondi elementi di distrazione…","気が散る項目を非表示…","隐藏干扰项…","방해 요소 가리기…","Скрыть отвлекающие объекты…","Ukryj rozpraszające elementy…","Dikkat Dağıtan Öğeleri Gizle…","Ẩn mục gây xao nhãng…"]),
("Email This Page", ["Enviar Esta Página por E-mail","Enviar esta página por correo","Envoyer cette page par e‑mail","Diese Seite per E-Mail senden","Invia questa pagina via email","このページをメールで送信","用邮件发送此页面","이 페이지를 이메일로 보내기","Отправить страницу по почте","Wyślij tę stronę e-mailem","Bu Sayfayı E-postayla Gönder","Gửi trang này qua email"]),
("Email Link to This Page", ["Enviar Link Desta Página por E-mail","Enviar enlace a esta página","Envoyer le lien de cette page","Link zu dieser Seite per E-Mail senden","Invia link a questa pagina","このページへのリンクをメールで送信","用邮件发送此页面的链接","이 페이지에 대한 링크를 이메일로 보내기","Отправить ссылку на страницу","Wyślij łącze do tej strony","Bu Sayfanın Bağlantısını E-postayla Gönder","Gửi liên kết tới trang này"]),
("Notes", ["Notas","Notas","Notes","Notizen","Note","メモ","备忘录","메모","Заметки","Notatki","Notlar","Ghi chú"]),
("Reminders", ["Lembretes","Recordatorios","Rappels","Erinnerungen","Promemoria","リマインダー","提醒事项","미리 알림","Напоминания","Przypomnienia","Anımsatıcılar","Lời nhắc"]),
("Downloads", ["Downloads","Descargas","Téléchargements","Downloads","Download","ダウンロード","下载","다운로드","Загрузки","Pobrane rzeczy","İndirilenler","Tải về"]),
("Stopped", ["Interrompido","Detenido","Arrêté","Gestoppt","Interrotto","停止","已停止","중단됨","Остановлено","Zatrzymano","Durduruldu","Đã dừng"]),
("Show in Finder", ["Mostrar no Finder","Mostrar en el Finder","Afficher dans le Finder","Im Finder zeigen","Mostra nel Finder","Finderに表示","在访达中显示","Finder에서 보기","Показать в Finder","Pokaż w Finderze","Finder’da Göster","Hiện trong Finder"]),
("Clear", ["Limpar","Borrar","Effacer","Löschen","Cancella","消去","清除","지우기","Очистить","Wymaż","Temizle","Xóa"]),
("New Empty Tab Group", ["Novo Grupo de Abas Vazio","Nuevo grupo de pestañas vacío","Nouveau groupe d’onglets vide","Neue leere Tabgruppe","Nuovo gruppo di pannelli vuoto","空のタブグループを新規作成","新建空白标签页组","새로운 빈 탭 그룹","Новая пустая группа вкладок","Nowa pusta grupa kart","Yeni Boş Sekme Grubu","Nhóm tab trống mới"]),
("New Tab Group with These Tabs", ["Novo Grupo com Estas Abas","Nuevo grupo con estas pestañas","Nouveau groupe avec ces onglets","Neue Tabgruppe mit diesen Tabs","Nuovo gruppo con questi pannelli","これらのタブで新規タブグループ","用这些标签页新建标签页组","이 탭으로 새로운 탭 그룹","Новая группа с этими вкладками","Nowa grupa z tymi kartami","Bu Sekmelerle Yeni Grup","Nhóm tab mới với các tab này"]),
("Duplicate Tab", ["Duplicar Aba","Duplicar pestaña","Dupliquer l’onglet","Tab duplizieren","Duplica pannello","タブを複製","复制标签页","탭 복제","Дублировать вкладку","Duplikuj kartę","Sekmeyi Çoğalt","Nhân bản tab"]),
("Move Tab to New Window", ["Mover Aba para Nova Janela","Mover pestaña a nueva ventana","Déplacer l’onglet vers une nouvelle fenêtre","Tab in neues Fenster bewegen","Sposta pannello in nuova finestra","タブを新規ウインドウに移動","将标签页移到新窗口","탭을 새로운 윈도우로 이동","Переместить вкладку в новое окно","Przenieś kartę do nowego okna","Sekmeyi Yeni Pencereye Taşı","Chuyển tab sang cửa sổ mới"]),
("Copy Link", ["Copiar Link","Copiar enlace","Copier le lien","Link kopieren","Copia link","リンクをコピー","拷贝链接","링크 복사","Скопировать ссылку","Kopiuj łącze","Bağlantıyı Kopyala","Sao chép liên kết"]),
("Open in New Tab", ["Abrir em Nova Aba","Abrir en una pestaña nueva","Ouvrir dans un nouvel onglet","In neuem Tab öffnen","Apri in un nuovo pannello","新規タブで開く","在新标签页中打开","새로운 탭에서 열기","Открыть в новой вкладке","Otwórz w nowej karcie","Yeni Sekmede Aç","Mở trong tab mới"]),
("Remove", ["Remover","Eliminar","Supprimer","Entfernen","Rimuovi","削除","移除","제거","Удалить","Usuń","Kaldır","Xóa"]),
];

/// o texto no idioma do WacOS (o inglês é o original)
pub fn t(en: &str) -> String {
    let l = idioma::current();
    if l == idioma::EN {
        return en.to_string();
    }
    let col = match l {
        idioma::PT => 0,
        idioma::ES => 1,
        idioma::FR => 2,
        idioma::DE => 3,
        idioma::IT => 4,
        idioma::JA => 5,
        idioma::ZH => 6,
        idioma::KO => 7,
        idioma::RU => 8,
        idioma::PL => 9,
        idioma::TR => 10,
        idioma::VI => 11,
        _ => return en.to_string(),
    };
    T.iter().find(|x| x.0 == en).map(|x| x.1[col].to_string()).unwrap_or_else(|| en.to_string())
}

#[cfg(test)]
mod testes {
    #[test]
    fn sem_repetidos() {
        let mut v: Vec<&str> = super::T.iter().map(|x| x.0).collect();
        v.sort();
        let n = v.len();
        v.dedup();
        assert_eq!(n, v.len());
    }
}
