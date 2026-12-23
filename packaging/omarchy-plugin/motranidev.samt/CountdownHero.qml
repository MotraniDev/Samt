import QtQuick
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// Top of the popup: how long until the next Adhan, or "Adhan now" with Stop.
Rectangle {
  id: hero

  property string language: "ar"
  property string prayerName: ""
  property string prayerTime: ""
  property string previousName: ""
  property string previousTime: ""
  property string countdownText: ""
  property string detail: ""
  property real progress: -1
  property bool urgent: false
  property bool animate: false
  property bool muted: false
  property string mutedLabel: ""
  property bool adhanNow: false
  property string alertName: ""
  property string alertTime: ""

  signal stopRequested()

  // These follow SAMT's own language rather than the shell's, so they sit in
  // the same language as the prayer names beside them.
  readonly property var labels: ({
    "ar": { until: "متبقي على أذان %1", now: "الأذان الآن", stop: "إيقاف الأذان" },
    "en": { until: "Time until %1 Adhan", now: "Adhan now", stop: "Stop Adhan" },
    "fr": { until: "Adhan de %1 dans", now: "C'est l'heure de l'adhan", stop: "Arrêter l'Adhan" },
    "es": { until: "Falta para el adhan de %1", now: "Adhan ahora", stop: "Detener Adhan" }
  })
  readonly property var label: labels[language.split("-")[0]] || labels["ar"]
  readonly property bool rtl: language.indexOf("ar") === 0
  readonly property color highlight: urgent ? "#F29E4C" : Commons.Color.accent

  implicitHeight: (adhanNow ? alertColumn.implicitHeight : countColumn.implicitHeight) + Style.space(20)
  radius: Style.cornerRadius
  color: Style.normalFill
  border.width: adhanNow ? 2 : 1
  border.color: adhanNow ? Commons.Color.accent : Commons.Color.popups.border

  // Isolate "name time" pairs so Arabic names never reorder the digits.
  function pair(name, time) {
    return "\u2068" + name + "\u2069 \u2066" + time + "\u2069"
  }

  Column {
    id: countColumn
    visible: !hero.adhanNow
    anchors.centerIn: parent
    width: parent.width - Style.space(20)
    spacing: Style.space(4)

    Text {
      textFormat: Text.PlainText
      width: parent.width
      horizontalAlignment: Text.AlignHCenter
      elide: Text.ElideRight
      text: hero.label.until.arg(hero.prayerName) + (hero.muted ? "  ·  " + hero.mutedLabel : "")
      color: Commons.Color.popups.text
      font.family: Style.font.family
      font.pixelSize: Style.font.subtitle
      font.bold: true
    }

    Text {
      id: digits
      textFormat: Text.PlainText
      width: parent.width
      horizontalAlignment: Text.AlignHCenter
      text: "\u2066" + hero.countdownText + "\u2069"
      color: hero.highlight
      font.family: Style.font.family
      font.pixelSize: Math.round(Style.font.displayLarge * 1.85)
      fontSizeMode: Text.HorizontalFit
      minimumPixelSize: Style.font.displayLarge
      font.bold: true

      // A gentle pulse in the last ten minutes.
      SequentialAnimation on opacity {
        running: hero.urgent && hero.animate && !hero.adhanNow && !Style.reduceMotion
        loops: Animation.Infinite
        onStopped: digits.opacity = 1
        NumberAnimation { to: 0.55; duration: 900; easing.type: Easing.InOutSine }
        NumberAnimation { to: 1.0; duration: 900; easing.type: Easing.InOutSine }
      }
    }

    Rectangle {
      id: track
      visible: hero.progress >= 0
      width: parent.width
      height: Style.space(6)
      radius: height / 2
      color: Qt.alpha(Commons.Color.popups.text, 0.16)

      // Fills from the reading start: right in Arabic, left otherwise.
      Rectangle {
        width: parent.width * Math.max(0, hero.progress)
        x: hero.rtl ? parent.width - width : 0
        height: parent.height
        radius: parent.radius
        color: hero.highlight
      }
    }

    Item {
      visible: hero.progress >= 0
      width: parent.width
      height: fromLabel.implicitHeight

      Text {
        id: fromLabel
        textFormat: Text.PlainText
        x: hero.rtl ? parent.width - width : 0
        text: hero.pair(hero.previousName, hero.previousTime)
        color: Commons.Color.popups.text
        opacity: 0.72
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
      }

      Text {
        textFormat: Text.PlainText
        x: hero.rtl ? 0 : parent.width - width
        text: hero.pair(hero.prayerName, hero.prayerTime)
        color: Commons.Color.popups.text
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        font.bold: true
      }
    }

    Text {
      textFormat: Text.PlainText
      visible: hero.detail.length > 0
      width: parent.width
      horizontalAlignment: Text.AlignHCenter
      elide: Text.ElideRight
      text: hero.detail
      color: Commons.Color.popups.text
      opacity: 0.6
      font.family: Style.font.family
      font.pixelSize: Style.font.caption
    }
  }

  Column {
    id: alertColumn
    visible: hero.adhanNow
    anchors.centerIn: parent
    width: parent.width - Style.space(20)
    spacing: Style.space(6)

    Text {
      textFormat: Text.PlainText
      width: parent.width
      horizontalAlignment: Text.AlignHCenter
      text: hero.label.now
      color: Commons.Color.popups.text
      font.family: Style.font.family
      font.pixelSize: Style.font.subtitle
      font.bold: true
    }

    Text {
      textFormat: Text.PlainText
      width: parent.width
      horizontalAlignment: Text.AlignHCenter
      text: hero.alertName
      color: Commons.Color.accent
      font.family: Style.font.family
      font.pixelSize: Math.round(Style.font.displayLarge * 1.5)
      font.bold: true
    }

    Text {
      textFormat: Text.PlainText
      width: parent.width
      horizontalAlignment: Text.AlignHCenter
      text: "\u2066" + hero.alertTime + "\u2069"
      color: Commons.Color.popups.text
      opacity: 0.72
      font.family: Style.font.family
      font.pixelSize: Style.font.title
    }

    Button {
      anchors.horizontalCenter: parent.horizontalCenter
      text: hero.label.stop
      bordered: true
      selected: true
      fontSize: Style.font.title
      horizontalPadding: Style.space(32)
      verticalPadding: Style.space(10)
      onClicked: hero.stopRequested()
    }
  }
}
