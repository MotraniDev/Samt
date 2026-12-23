import QtQuick
import Quickshell
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui

BarWidget {
  id: root
  moduleName: "motranidev.samt"
  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight

  // Previewable properties (also settable via `omarchy agent look plugin --set ...`).
  property string samtBin: "samt-linux"
  property bool popupOpen: false
  property bool hasData: false
  property bool daemonRunning: false
  property bool alertActive: false
  property bool muted: false
  property string locationName: ""
  property string gregorianDate: ""
  property string hijriLabel: ""
  property string nextPrayerName: ""
  property string nextPrayerTime: ""
  property double nextPrayerEpochMs: 0
  property string countdownText: ""
  property string prevPrayerName: ""
  property string prevPrayerTime: ""
  property double prevPrayerEpochMs: 0
  property double nowMs: Date.now()
  property string alertKind: ""
  property string alertPrayerName: ""
  property string alertTime: ""
  readonly property bool adhanNow: alertActive && alertKind === "PrayerStart"
  // 0..1 from the previous prayer to the next, or -1 when unknown.
  readonly property real progress: (prevPrayerEpochMs > 0 && nextPrayerEpochMs > prevPrayerEpochMs)
    ? Math.max(0, Math.min(1, (nowMs - prevPrayerEpochMs) / (nextPrayerEpochMs - prevPrayerEpochMs)))
    : -1
  readonly property bool finalStretch: nextPrayerEpochMs - nowMs > 0 && nextPrayerEpochMs - nowMs <= 600000
  property string qiblaBearing: ""
  property string qiblaOctant: ""
  property var prayers: []
  property string uiLanguage: "ar"

  Translations {
    id: strings
    directory: Qt.resolvedUrl("i18n")
  }

  function close() {
    popupOpen = false
  }

  function ensureLatinDigits(input) {
    var s = String(input === undefined || input === null ? "" : input)
    var out = ""
    for (var i = 0; i < s.length; i++) {
      var code = s.charCodeAt(i)
      if (code >= 0x0660 && code <= 0x0669) {
        out += String.fromCharCode(48 + (code - 0x0660))
      } else if (code >= 0x06F0 && code <= 0x06F9) {
        out += String.fromCharCode(48 + (code - 0x06F0))
      } else {
        out += s.charAt(i)
      }
    }
    return out
  }

  // Neutralize markup before passing dynamic text to Omarchy-owned tooltip sinks.
  function plainTextOnly(input) {
    var s = ensureLatinDigits(input)
    s = s.replace(/[<>]/g, "")
    s = s.replace(/&/g, "and")
    if (s.length > 160) {
      s = s.substring(0, 160)
    }
    return s.trim()
  }

  function formatCountdownMs(diffMs) {
    if (diffMs <= 0) return "00:00:00"
    var totalSec = Math.floor(diffMs / 1000)
    var h = Math.floor(totalSec / 3600)
    var m = Math.floor((totalSec % 3600) / 60)
    var s = totalSec % 60
    function pad(n) { return n < 10 ? "0" + String(n) : String(n) }
    return pad(h) + ":" + pad(m) + ":" + pad(s)
  }

  function barLabelText() {
    var icon = muted ? "󰂛" : "󰖔"
    if (nextPrayerName.length === 0 && nextPrayerTime.length === 0) {
      return icon
    }
    var parts = []
    if (nextPrayerName.length > 0) parts.push("\u2067" + ensureLatinDigits(nextPrayerName) + "\u2069")
    if (nextPrayerTime.length > 0) parts.push("\u2066" + ensureLatinDigits(nextPrayerTime) + "\u2069")
    return "\u2066" + icon + "  " + parts.join(" ") + "\u2069"
  }

  function buildTooltip() {
    if (!hasData && nextPrayerName.length === 0) {
      return plainTextOnly(strings.t("tooltip.offline"))
    }
    var cd = countdownText.length > 0 ? countdownText : "--:--:--"
    var base = strings.t("tooltip.next")
      .arg(plainTextOnly(nextPrayerName))
      .arg(plainTextOnly(nextPrayerTime))
      .arg(plainTextOnly(cd))
    if (muted) {
      base = base + " · " + plainTextOnly(strings.t("tooltip.muted"))
    }
    return plainTextOnly(base)
  }

  function refresh() {
    if (!statusProc.running) {
      statusProc.running = true
    }
  }

  function runAction(args) {
    actionProc.command = [root.samtBin].concat(args)
    if (!actionProc.running) {
      actionProc.running = true
    }
  }

  function applyStatus(raw) {
    var data = null
    try {
      data = JSON.parse(raw)
    } catch (e) {
      hasData = false
      return
    }
    if (!data || typeof data !== "object") {
      hasData = false
      return
    }

    hasData = true
    daemonRunning = Boolean(data.daemon_running)
    muted = Boolean(data.muted)
    alertActive = data.active_alert !== null && data.active_alert !== undefined
    uiLanguage = String(data.language || "ar")
    var isAr = uiLanguage.indexOf("ar") === 0

    locationName = ensureLatinDigits(data.location_name || "")
    gregorianDate = ensureLatinDigits(data.gregorian_date || "")
    if (data.hijri_date && typeof data.hijri_date === "object") {
      hijriLabel = ensureLatinDigits(
        String(data.hijri_date.day || "") + "/" +
        String(data.hijri_date.month || "") + "/" +
        String(data.hijri_date.year || "")
      )
    } else {
      hijriLabel = ""
    }

    nextPrayerName = ensureLatinDigits(
      isAr ? (data.next_prayer_name_ar || data.next_prayer_name_en || "") : (data.next_prayer_name_en || data.next_prayer_name_ar || "")
    )
    nextPrayerTime = ensureLatinDigits(data.next_prayer_time_hm || "")
    nextPrayerEpochMs = Number(data.next_prayer_epoch_ms || 0)
    prevPrayerName = ensureLatinDigits(
      isAr ? (data.prev_prayer_name_ar || "") : (data.prev_prayer_name_en || "")
    )
    prevPrayerTime = ensureLatinDigits(data.prev_prayer_time_hm || "")
    prevPrayerEpochMs = Number(data.prev_prayer_epoch_ms || 0)
    var alert = alertActive ? data.active_alert : null
    alertKind = alert ? String(alert.kind || "") : ""
    alertPrayerName = alert ? ensureLatinDigits(isAr ? alert.prayer_name_ar : alert.prayer_name_en) : ""
    alertTime = alert ? ensureLatinDigits(alert.time_hm || "") : ""
    nowMs = Date.now()
    countdownText = ensureLatinDigits(data.countdown_hms || "")
    qiblaBearing = ensureLatinDigits(data.qibla_bearing_deg !== undefined ? String(data.qibla_bearing_deg) : "")
    qiblaOctant = ensureLatinDigits(data.qibla_octant || "")

    var list = []
    if (Array.isArray(data.prayers)) {
      var limit = Math.min(data.prayers.length, 12)
      for (var i = 0; i < limit; i++) {
        var row = data.prayers[i]
        if (!row || typeof row !== "object") continue
        list.push({
          id: String(row.id || ""),
          label: ensureLatinDigits(isAr ? (row.name_ar || row.name_en || "") : (row.name_en || row.name_ar || "")),
          time: ensureLatinDigits(row.time_hm || ""),
          isNext: Boolean(row.is_next),
          isPassed: Boolean(row.is_passed)
        })
      }
    }
    prayers = list
  }

  Component.onCompleted: refresh()

  Timer {
    id: pollTimer
    // Quicker while someone is looking or an alert may end at any moment.
    interval: (root.popupOpen || root.alertActive) ? 2000 : 15000
    repeat: true
    running: true
    onTriggered: root.refresh()
  }

  Timer {
    id: countdownTimer
    interval: 1000
    repeat: true
    running: root.nextPrayerEpochMs > 0
    onTriggered: {
      root.nowMs = Date.now()
      var diff = root.nextPrayerEpochMs - root.nowMs
      if (diff <= 0) {
        root.countdownText = "00:00:00"
        root.refresh()
      } else {
        root.countdownText = root.formatCountdownMs(diff)
      }
    }
  }

  Process {
    id: statusProc
    command: [root.samtBin, "status", "--json"]
    stdout: StdioCollector {
      waitForEnd: true
      onStreamFinished: root.applyStatus(text)
    }
    onExited: function(exitCode) {
      if (exitCode !== 0) {
        root.hasData = false
        root.daemonRunning = false
      }
    }
  }

  Process {
    id: actionProc
    command: [root.samtBin, "status", "--json"]
    onExited: root.refresh()
  }

  WidgetButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    active: root.alertActive
    text: root.barLabelText()
    tooltipText: root.buildTooltip()
    onPressed: function(mouseButton) {
      if (mouseButton === Qt.RightButton) {
        Quickshell.execDetached([root.samtBin, "activate"])
      } else {
        root.popupOpen = !root.popupOpen
        if (root.popupOpen) {
          root.refresh()
        }
      }
    }
  }

  PopupCard {
    id: popup
    anchorItem: root
    bar: root.bar
    owner: root
    open: root.popupOpen
    contentWidth: popup.fittedContentWidth(Style.space(288))
    contentHeight: popup.fittedContentHeight(column.implicitHeight)

    Column {
      id: column
      width: parent.width
      spacing: Style.space(8)

      // Signature element: the countdown to the next Adhan, or "Adhan now".
      CountdownHero {
        visible: root.adhanNow || (root.countdownText.length > 0 && root.nextPrayerName.length > 0)
        width: parent.width
        language: root.uiLanguage
        prayerName: root.nextPrayerName
        prayerTime: root.nextPrayerTime
        previousName: root.prevPrayerName
        previousTime: root.prevPrayerTime
        countdownText: root.countdownText
        progress: root.progress
        urgent: root.finalStretch
        animate: root.popupOpen
        adhanNow: root.adhanNow
        alertName: root.alertPrayerName
        alertTime: root.alertTime
        muted: root.muted
        mutedLabel: strings.t("status.muted")
        detail: {
          var parts = []
          if (root.locationName.length > 0) parts.push(root.locationName)
          if (root.hijriLabel.length > 0) parts.push(root.hijriLabel)
          if (root.gregorianDate.length > 0) parts.push(root.gregorianDate)
          return parts.join("  ·  ")
        }
        onStopRequested: root.runAction(["dismiss-alert"])
      }

      // Compact fallback header when offline / before first status snapshot arrives.
      Column {
        visible: !(root.adhanNow || (root.countdownText.length > 0 && root.nextPrayerName.length > 0))
        width: parent.width
        spacing: Style.space(2)

        Text {
          textFormat: Text.PlainText
          text: strings.t("title")
          color: Commons.Color.popups.text
          font.family: Style.font.family
          font.pixelSize: Style.font.subtitle
          font.bold: true
        }

        Text {
          textFormat: Text.PlainText
          visible: root.locationName.length > 0
          width: parent.width
          elide: Text.ElideRight
          text: root.locationName
          color: Commons.Color.popups.text
          opacity: 0.8
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
        }
      }

      Rectangle {
        width: parent.width
        height: 1
        color: Commons.Color.popups.border
        opacity: 0.45
      }

      Column {
        width: parent.width
        spacing: Style.space(4)

        Repeater {
          model: root.prayers

          delegate: Row {
            required property var modelData
            width: parent.width
            spacing: Style.space(8)

            Text {
              textFormat: Text.PlainText
              width: parent.width - Style.space(64)
              text: modelData.label
              color: modelData.isNext ? Commons.Color.accent : Commons.Color.popups.text
              opacity: modelData.isPassed && !modelData.isNext ? 0.55 : 1.0
              font.family: Style.font.family
              font.pixelSize: Style.font.body
              font.bold: modelData.isNext
            }

            Text {
              textFormat: Text.PlainText
              width: Style.space(56)
              horizontalAlignment: Text.AlignRight
              text: modelData.time
              color: modelData.isNext ? Commons.Color.accent : Commons.Color.popups.text
              opacity: modelData.isPassed && !modelData.isNext ? 0.55 : 1.0
              font.family: Style.font.family
              font.pixelSize: Style.font.body
              font.bold: modelData.isNext
            }
          }
        }

        Text {
          textFormat: Text.PlainText
          visible: root.prayers.length === 0
          width: parent.width
          wrapMode: Text.Wrap
          text: strings.t("status.empty")
          color: Commons.Color.popups.text
          opacity: 0.7
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
        }
      }

      Text {
        textFormat: Text.PlainText
        visible: root.qiblaBearing.length > 0
        width: parent.width
        text: strings.t("status.qibla").arg(root.qiblaBearing).arg(root.qiblaOctant)
        color: Commons.Color.popups.text
        opacity: 0.65
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
      }

      Text {
        textFormat: Text.PlainText
        visible: root.hasData && !root.daemonRunning
        width: parent.width
        text: strings.t("status.daemon_off")
        color: Commons.Color.popups.text
        opacity: 0.65
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
      }

      Row {
        width: parent.width
        spacing: Style.space(6)

        Button {
          text: strings.t("action.open")
          onClicked: {
            root.popupOpen = false
            Quickshell.execDetached([root.samtBin, "activate"])
          }
        }

        Button {
          text: root.muted ? strings.t("action.unmute") : strings.t("action.mute")
          onClicked: root.runAction(["toggle-mute"])
        }

        Button {
          visible: root.alertActive && !root.adhanNow
          text: strings.t("action.dismiss")
          onClicked: root.runAction(["dismiss-alert"])
        }
      }
    }
  }
}
