package com.motranisoft.samt.feature.timetable

/** One printed line; [cells] in the order of the headers. */
data class SheetRow(val cells: List<String>, val friday: Boolean)

/** Everything on the printed page, already in the user's language. */
data class Sheet(
    val language: String,
    val title: String,
    /** Under the title: the place, the method, the Hijri months. */
    val facts: List<String>,
    val headers: List<String>,
    val rows: List<SheetRow>,
    val notes: List<String>,
)

/** A font carried in the page itself, so that the print needs no other file. */
data class PageFont(val regular: String, val bold: String)

private fun escape(text: String) = text
    .replace("&", "&amp;")
    .replace("<", "&lt;")
    .replace(">", "&gt;")
    .replace("\"", "&quot;")

private fun face(weight: String, base64: String) =
    "@font-face { font-family: 'Sheet'; font-weight: $weight; " +
        "src: url(data:font/ttf;base64,$base64) format('truetype'); }"

/** One A4 page, right to left in Arabic. */
fun timetableHtml(sheet: Sheet, font: PageFont?): String = buildString {
    val direction = if (sheet.language == "ar") "rtl" else "ltr"
    append("<!doctype html><html lang=\"${sheet.language}\" dir=\"$direction\"><head><meta charset=\"utf-8\">")
    append("<title>${escape(sheet.title)}</title><style>")
    font?.let {
        append(face("normal", it.regular))
        append(face("bold", it.bold))
    }
    append(
        """
        @page { size: A4; margin: 10mm; }
        * { -webkit-print-color-adjust: exact; print-color-adjust: exact; }
        body { font-family: 'Sheet', serif; margin: 0; padding: 0 1px; color: #111; font-size: 11pt; line-height: 1.3; }
        h1 { font-size: 16pt; margin: 0 0 2pt; text-align: center; }
        p { margin: 0; text-align: center; }
        table { width: 100%; border-collapse: collapse; margin: 8pt 0; }
        thead { display: table-header-group; }
        tr { page-break-inside: avoid; }
        th, td { border: 0.5pt solid #777; padding: 1.5pt 3pt; text-align: center; white-space: nowrap; }
        th { background: #e8e2cf; }
        tr.friday td { background: #f1efe8; font-weight: bold; }
        .notes p { font-size: 9.5pt; text-align: start; }
        """.trimIndent(),
    )
    append("</style></head><body>")
    append("<h1>${escape(sheet.title)}</h1>")
    sheet.facts.forEach { append("<p>${escape(it)}</p>") }
    append("<table><thead><tr>")
    sheet.headers.forEach { append("<th>${escape(it)}</th>") }
    append("</tr></thead><tbody>")
    sheet.rows.forEach { row ->
        append(if (row.friday) "<tr class=\"friday\">" else "<tr>")
        row.cells.forEach { append("<td>${escape(it)}</td>") }
        append("</tr>")
    }
    append("</tbody></table><div class=\"notes\">")
    sheet.notes.forEach { append("<p>${escape(it)}</p>") }
    append("</div></body></html>")
}
