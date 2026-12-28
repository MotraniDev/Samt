package com.motranisoft.samt.feature.help

/** The colours of the app as `#rrggbb`. */
data class HelpColors(
    val dark: Boolean,
    val background: String,
    val card: String,
    val text: String,
    val accent: String,
)

/**
 * The built page in the app's colours, whatever the phone's own theme. The screen already
 * has a title, so the page's is hidden and only its search box stays on top.
 */
fun themedHelp(page: String, colors: HelpColors): String {
    val style = with(colors) {
        "<style>" +
            ":root{color-scheme:${if (dark) "dark" else "light"};--accent:$accent}" +
            "body,header{background:$background;color:$text}" +
            "input{background:$card;color:$text}" +
            "h1{display:none}" +
            "</style>\n"
    }
    return page.replaceFirst("<header>", "$style<header>")
}
