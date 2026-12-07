// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

// UI strings in the 12 app locales. Order of every entry:
// en, de, es, fr, it, pt, nl, pl, tr, ru, ja, zh

import type { PluginLocale } from "./protocol";

const ORDER: PluginLocale[] = ["en", "de", "es", "fr", "it", "pt", "nl", "pl", "tr", "ru", "ja", "zh"];

const S = {
  select: ["Select", "Auswählen", "Seleccionar", "Sélection", "Seleziona", "Selecionar", "Selecteren", "Zaznacz", "Seç", "Выбор", "選択", "选择"],
  hand: ["Hand", "Hand", "Mano", "Main", "Mano", "Mão", "Hand", "Rączka", "El", "Рука", "手のひら", "抓手"],
  sticky: ["Sticky note", "Haftnotiz", "Nota adhesiva", "Note adhésive", "Foglietto", "Nota adesiva", "Plakbriefje", "Karteczka", "Yapışkan not", "Стикер", "付箋", "便利贴"],
  text: ["Text", "Text", "Texto", "Texte", "Testo", "Texto", "Tekst", "Tekst", "Metin", "Текст", "テキスト", "文本"],
  shape: ["Shape", "Form", "Forma", "Forme", "Forma", "Forma", "Vorm", "Kształt", "Şekil", "Фигура", "図形", "形状"],
  connector: ["Connector", "Verbinder", "Conector", "Connecteur", "Connettore", "Conector", "Verbinding", "Łącznik", "Bağlayıcı", "Соединитель", "コネクタ", "连接线"],
  pen: ["Pen", "Stift", "Lápiz", "Stylo", "Penna", "Caneta", "Pen", "Pióro", "Kalem", "Перо", "ペン", "画笔"],
  frame: ["Frame", "Rahmen", "Marco", "Cadre", "Cornice", "Moldura", "Frame", "Ramka", "Çerçeve", "Рамка", "フレーム", "框架"],
  image: ["Image", "Bild", "Imagen", "Image", "Immagine", "Imagem", "Afbeelding", "Obraz", "Görsel", "Изображение", "画像", "图片"],
  rect: ["Rectangle", "Rechteck", "Rectángulo", "Rectangle", "Rettangolo", "Retângulo", "Rechthoek", "Prostokąt", "Dikdörtgen", "Прямоугольник", "長方形", "矩形"],
  rounded: ["Rounded", "Abgerundet", "Redondeado", "Arrondi", "Arrotondato", "Arredondado", "Afgerond", "Zaokrąglony", "Yuvarlak köşe", "Скруглённый", "角丸", "圆角"],
  ellipse: ["Ellipse", "Ellipse", "Elipse", "Ellipse", "Ellisse", "Elipse", "Ellips", "Elipsa", "Elips", "Эллипс", "楕円", "椭圆"],
  diamond: ["Diamond", "Raute", "Rombo", "Losange", "Rombo", "Losango", "Ruit", "Romb", "Eşkenar dörtgen", "Ромб", "ひし形", "菱形"],
  triangle: ["Triangle", "Dreieck", "Triángulo", "Triangle", "Triangolo", "Triângulo", "Driehoek", "Trójkąt", "Üçgen", "Треугольник", "三角形", "三角形"],
  addImage: ["Add image...", "Bild hinzufügen...", "Añadir imagen...", "Ajouter une image...", "Aggiungi immagine...", "Adicionar imagem...", "Afbeelding toevoegen...", "Dodaj obraz...", "Görsel ekle...", "Добавить изображение...", "画像を追加...", "添加图片..."],
  noImages: ["No images in this note yet", "Noch keine Bilder in dieser Notiz", "Aún no hay imágenes en esta nota", "Pas encore d'images dans cette note", "Ancora nessuna immagine in questa nota", "Ainda não há imagens nesta nota", "Nog geen afbeeldingen in deze notitie", "Brak obrazów w tej notatce", "Bu notta henüz görsel yok", "В заметке пока нет изображений", "このメモにはまだ画像がありません", "此便签中还没有图片"],
  zoomIn: ["Zoom in", "Vergrößern", "Acercar", "Zoom avant", "Ingrandisci", "Aproximar", "Inzoomen", "Powiększ", "Yakınlaştır", "Увеличить", "拡大", "放大"],
  zoomOut: ["Zoom out", "Verkleinern", "Alejar", "Zoom arrière", "Riduci", "Afastar", "Uitzoomen", "Pomniejsz", "Uzaklaştır", "Уменьшить", "縮小", "缩小"],
  zoomReset: ["Zoom to 100 %", "Auf 100 % zoomen", "Zoom al 100 %", "Zoom à 100 %", "Zoom al 100 %", "Zoom em 100 %", "Zoomen naar 100 %", "Powiększenie 100 %", "%100 yakınlaştır", "Масштаб 100 %", "100 % に拡大", "缩放到 100%"],
  fit: ["Fit to content", "An Inhalt anpassen", "Ajustar al contenido", "Ajuster au contenu", "Adatta al contenuto", "Ajustar ao conteúdo", "Passend maken", "Dopasuj do zawartości", "İçeriğe sığdır", "По содержимому", "内容に合わせる", "适应内容"],
  undo: ["Undo", "Rückgängig", "Deshacer", "Annuler", "Annulla", "Desfazer", "Ongedaan maken", "Cofnij", "Geri al", "Отменить", "元に戻す", "撤销"],
  redo: ["Redo", "Wiederholen", "Rehacer", "Rétablir", "Ripeti", "Refazer", "Opnieuw", "Ponów", "Yinele", "Повторить", "やり直し", "重做"],
  more: ["More tools", "Weitere Werkzeuge", "Más herramientas", "Plus d'outils", "Altri strumenti", "Mais ferramentas", "Meer gereedschap", "Więcej narzędzi", "Diğer araçlar", "Другие инструменты", "その他のツール", "更多工具"],
  zoom: ["Zoom", "Zoom", "Zoom", "Zoom", "Zoom", "Zoom", "Zoom", "Powiększenie", "Yakınlaştırma", "Масштаб", "ズーム", "缩放"],
  color: ["Colour", "Farbe", "Color", "Couleur", "Colore", "Cor", "Kleur", "Kolor", "Renk", "Цвет", "色", "颜色"],
  fill: ["Fill", "Füllung", "Relleno", "Remplissage", "Riempimento", "Preenchimento", "Vulling", "Wypełnienie", "Dolgu", "Заливка", "塗り", "填充"],
  stroke: ["Line", "Linie", "Línea", "Trait", "Linea", "Linha", "Lijn", "Linia", "Çizgi", "Линия", "線", "线条"],
  noFill: ["No fill", "Keine Füllung", "Sin relleno", "Sans remplissage", "Nessun riempimento", "Sem preenchimento", "Geen vulling", "Bez wypełnienia", "Dolgu yok", "Без заливки", "塗りなし", "无填充"],
  width: ["Width", "Stärke", "Grosor", "Épaisseur", "Spessore", "Espessura", "Dikte", "Grubość", "Kalınlık", "Толщина", "太さ", "粗细"],
  smaller: ["Smaller", "Kleiner", "Más pequeño", "Plus petit", "Più piccolo", "Menor", "Kleiner", "Mniejszy", "Daha küçük", "Меньше", "小さく", "缩小"],
  larger: ["Larger", "Größer", "Más grande", "Plus grand", "Più grande", "Maior", "Groter", "Większy", "Daha büyük", "Больше", "大きく", "放大"],
  bold: ["Bold", "Fett", "Negrita", "Gras", "Grassetto", "Negrito", "Vet", "Pogrubienie", "Kalın", "Жирный", "太字", "粗体"],
  align: ["Alignment", "Ausrichtung", "Alineación", "Alignement", "Allineamento", "Alinhamento", "Uitlijning", "Wyrównanie", "Hizalama", "Выравнивание", "配置", "对齐"],
  toFront: ["Bring to front", "Nach vorne", "Traer al frente", "Premier plan", "Porta in primo piano", "Trazer para frente", "Naar voren", "Na wierzch", "Öne getir", "На передний план", "最前面へ", "置于顶层"],
  toBack: ["Send to back", "Nach hinten", "Enviar al fondo", "Arrière-plan", "Porta in fondo", "Enviar para trás", "Naar achteren", "Na spód", "Arkaya gönder", "На задний план", "最背面へ", "置于底层"],
  duplicate: ["Duplicate", "Duplizieren", "Duplicar", "Dupliquer", "Duplica", "Duplicar", "Dupliceren", "Duplikuj", "Çoğalt", "Дублировать", "複製", "复制"],
  lock: ["Lock", "Sperren", "Bloquear", "Verrouiller", "Blocca", "Bloquear", "Vergrendelen", "Zablokuj", "Kilitle", "Закрепить", "ロック", "锁定"],
  unlock: ["Unlock", "Entsperren", "Desbloquear", "Déverrouiller", "Sblocca", "Desbloquear", "Ontgrendelen", "Odblokuj", "Kilidi aç", "Открепить", "ロック解除", "解锁"],
  delete: ["Delete", "Löschen", "Eliminar", "Supprimer", "Elimina", "Excluir", "Verwijderen", "Usuń", "Sil", "Удалить", "削除", "删除"],
  straight: ["Straight", "Gerade", "Recto", "Droit", "Dritto", "Reto", "Recht", "Prosty", "Düz", "Прямой", "直線", "直线"],
  elbow: ["Elbow", "Gewinkelt", "En codo", "Coudé", "A gomito", "Cotovelo", "Haaks", "Łamany", "Dirsek", "Ломаный", "カギ線", "折线"],
  curve: ["Curved", "Gebogen", "Curvo", "Courbe", "Curvo", "Curvo", "Gebogen", "Krzywa", "Eğri", "Кривой", "曲線", "曲线"],
  startArrow: ["Start arrow", "Pfeil am Anfang", "Flecha inicial", "Flèche de début", "Freccia iniziale", "Seta inicial", "Pijl aan begin", "Strzałka na początku", "Başlangıç oku", "Стрелка в начале", "始点の矢印", "起点箭头"],
  endArrow: ["End arrow", "Pfeil am Ende", "Flecha final", "Flèche de fin", "Freccia finale", "Seta final", "Pijl aan eind", "Strzałka na końcu", "Bitiş oku", "Стрелка в конце", "終点の矢印", "终点箭头"],
  dashed: ["Dashed", "Gestrichelt", "Discontinuo", "Pointillé", "Tratteggiato", "Tracejado", "Gestreept", "Przerywana", "Kesikli", "Пунктир", "破線", "虚线"],
  label: ["Label", "Beschriftung", "Etiqueta", "Libellé", "Etichetta", "Rótulo", "Label", "Etykieta", "Etiket", "Подпись", "ラベル", "标签"],
  emptyHint: ["Double-click for a sticky note · N, T, S, L, P, F for tools", "Doppelklick für eine Haftnotiz · N, T, S, L, P, F für Werkzeuge", "Doble clic para una nota adhesiva · N, T, S, L, P, F para herramientas", "Double-clic pour une note adhésive · N, T, S, L, P, F pour les outils", "Doppio clic per un foglietto · N, T, S, L, P, F per gli strumenti", "Clique duas vezes para uma nota adesiva · N, T, S, L, P, F para ferramentas", "Dubbelklik voor een plakbriefje · N, T, S, L, P, F voor gereedschap", "Kliknij dwukrotnie, by dodać karteczkę · N, T, S, L, P, F – narzędzia", "Yapışkan not için çift tıklayın · Araçlar için N, T, S, L, P, F", "Двойной щелчок — стикер · N, T, S, L, P, F — инструменты", "ダブルクリックで付箋 · N、T、S、L、P、F でツール", "双击添加便利贴 · N、T、S、L、P、F 切换工具"],
  saved: ["Saved", "Gespeichert", "Guardado", "Enregistré", "Salvato", "Salvo", "Opgeslagen", "Zapisano", "Kaydedildi", "Сохранено", "保存済み", "已保存"],
  saving: ["Saving...", "Speichern...", "Guardando...", "Enregistrement...", "Salvataggio...", "Salvando...", "Opslaan...", "Zapisywanie...", "Kaydediliyor...", "Сохранение...", "保存中...", "正在保存..."],
  saveError: ["Not saved", "Nicht gespeichert", "No guardado", "Non enregistré", "Non salvato", "Não salvo", "Niet opgeslagen", "Nie zapisano", "Kaydedilmedi", "Не сохранено", "未保存", "未保存"],
  readOnly: ["Read only", "Nur lesen", "Solo lectura", "Lecture seule", "Sola lettura", "Somente leitura", "Alleen lezen", "Tylko odczyt", "Salt okunur", "Только чтение", "読み取り専用", "只读"],
  tooLarge: ["This change would make the board larger than 4 MB, so it was not applied.", "Diese Änderung würde das Board größer als 4 MB machen und wurde nicht übernommen.", "Este cambio haría que la pizarra superara los 4 MB, así que no se aplicó.", "Cette modification rendrait le tableau plus grand que 4 Mo ; elle n'a pas été appliquée.", "Questa modifica renderebbe la lavagna più grande di 4 MB e non è stata applicata.", "Esta alteração deixaria o quadro com mais de 4 MB e não foi aplicada.", "Deze wijziging zou het bord groter dan 4 MB maken en is niet toegepast.", "Ta zmiana powiększyłaby tablicę ponad 4 MB, więc jej nie zastosowano.", "Bu değişiklik panoyu 4 MB'tan büyük yapacağı için uygulanmadı.", "Это изменение сделало бы доску больше 4 МБ, поэтому оно не применено.", "この変更でボードが 4 MB を超えるため、適用しませんでした。", "此更改会使白板超过 4 MB，因此未应用。"],
  missingImage: ["Image missing", "Bild fehlt", "Falta la imagen", "Image manquante", "Immagine mancante", "Imagem ausente", "Afbeelding ontbreekt", "Brak obrazu", "Görsel eksik", "Изображение отсутствует", "画像がありません", "图片缺失"],
  loading: ["Loading board...", "Board wird geladen...", "Cargando pizarra...", "Chargement du tableau...", "Caricamento lavagna...", "Carregando quadro...", "Bord laden...", "Wczytywanie tablicy...", "Pano yükleniyor...", "Загрузка доски...", "ボードを読み込んでいます...", "正在加载白板..."],
  frameTitle: ["Frame", "Rahmen", "Marco", "Cadre", "Cornice", "Moldura", "Frame", "Ramka", "Çerçeve", "Рамка", "フレーム", "框架"],
  board: ["Whiteboard", "Whiteboard", "Pizarra", "Tableau blanc", "Lavagna", "Quadro branco", "Whiteboard", "Tablica", "Beyaz tahta", "Доска", "ホワイトボード", "白板"],
  tools: ["Tools", "Werkzeuge", "Herramientas", "Outils", "Strumenti", "Ferramentas", "Gereedschap", "Narzędzia", "Araçlar", "Инструменты", "ツール", "工具"],
} satisfies Record<string, string[]>;

export type StringKey = keyof typeof S;

let current: PluginLocale = "en";

export function setLocale(locale: PluginLocale): void {
  current = locale;
}

export function tr(key: StringKey): string {
  const list = S[key];
  return list[ORDER.indexOf(current)] ?? list[0];
}
