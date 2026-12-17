#include "preferences.h"

#include <QCoreApplication>
#include <QGuiApplication>
#include <QLocale>
#include <QMap>
#include <QSysInfo>
#include <QTranslator>
#include <QVariantMap>
#include <QtGlobal>
#include <QtQml/qqml.h>

namespace {
constexpr const char* kLanguage = "ui/language";
constexpr const char* kAccent = "ui/accent";
constexpr const char* kReduceMotion = "ui/reduceMotion";
constexpr const char* kTheme = "ui/theme";
constexpr const char* kTransparency = "ui/transparency";
constexpr const char* kStartTab = "ui/startTab";

const QMap<QString, QColor>& accentTable()
{
  static const QMap<QString, QColor> table{
    { QStringLiteral("lime"), QColor(QStringLiteral("#8BEA35")) },
    { QStringLiteral("sky"), QColor(QStringLiteral("#5AB0FF")) },
    { QStringLiteral("violet"), QColor(QStringLiteral("#B18CFF")) },
    { QStringLiteral("amber"), QColor(QStringLiteral("#FFC46B")) },
    { QStringLiteral("rose"), QColor(QStringLiteral("#FF7A9C")) },
  };
  return table;
}
} // namespace

Preferences::Preferences(QObject* parent)
  : QObject(parent)
  , settings_()
{
  language_ = normaliseLanguage(settings_.value(kLanguage, detectLanguage()).toString());
  accent_ = normaliseAccent(settings_.value(kAccent, QStringLiteral("lime")).toString());
  reduceMotion_ = settings_.value(kReduceMotion, false).toBool();
  theme_ = normaliseTheme(settings_.value(kTheme, QStringLiteral("dark")).toString());
  transparency_ =
    settings_.value(kTransparency, 1.0).toReal();
  transparency_ = qBound<qreal>(0.55, transparency_, 1.0);
  startTab_ = normaliseTab(settings_.value(kStartTab, QStringLiteral("home")).toString());

  const QString platform = QGuiApplication::platformName();
  if (platform == QStringLiteral("xcb")) {
    platform_ = QStringLiteral("X11");
  } else if (platform == QStringLiteral("wayland")) {
    platform_ = QStringLiteral("Wayland");
  } else {
    platform_ = platform.isEmpty() ? QStringLiteral("unknown") : platform;
  }

  installTranslator(language_);
  QLocale::setDefault(QLocale(language_));
}

Preferences::~Preferences()
{
  if (translator_) {
    QCoreApplication::removeTranslator(translator_);
  }
}

QString Preferences::detectLanguage()
{
  const QString name = QLocale::system().name(); // e.g. id_ID, ja_JP, es_ES
  const QString prefix = name.left(2).toLower();
  if (prefix == QLatin1String("id") || prefix == QLatin1String("ja")
      || prefix == QLatin1String("es")) {
    return prefix;
  }
  return QStringLiteral("en");
}

QString Preferences::normaliseLanguage(const QString& code)
{
  const QString prefix = code.left(2).toLower();
  if (prefix == QLatin1String("id") || prefix == QLatin1String("ja")
      || prefix == QLatin1String("es") || prefix == QLatin1String("en")) {
    return prefix;
  }
  return QStringLiteral("en");
}

QString Preferences::normaliseAccent(const QString& accent)
{
  const QString id = accent.toLower();
  return accentTable().contains(id) ? id : QStringLiteral("lime");
}

QString Preferences::normaliseTheme(const QString& theme)
{
  const QString id = theme.toLower();
  if (id == QLatin1String("light") || id == QLatin1String("purple")) {
    return id;
  }
  return QStringLiteral("dark");
}

QString Preferences::normaliseTab(const QString& tab)
{
  static const QStringList tabs{
    QStringLiteral("home"),     QStringLiteral("effects"),
    QStringLiteral("soundboard"), QStringLiteral("devices"),
    QStringLiteral("settings"), QStringLiteral("about"),
    QStringLiteral("help"),
  };
  const QString id = tab.toLower();
  if (id == QLatin1String("streams") || id == QLatin1String("routing")) {
    return QStringLiteral("devices");
  }
  return tabs.contains(id) ? id : QStringLiteral("home");
}

QColor Preferences::accentColor() const
{
  return accentTable().value(accent_, accentTable().value(QStringLiteral("lime")));
}

QVariantList Preferences::languages() const
{
  QVariantList list;
  const auto add = [&list](const char* id, const QString& label) {
    QVariantMap entry;
    entry.insert(QStringLiteral("id"), QString::fromLatin1(id));
    entry.insert(QStringLiteral("label"), label);
    list.append(entry);
  };
  add("en", QStringLiteral("English"));
  add("id", QStringLiteral("Bahasa Indonesia"));
  add("ja", QStringLiteral("日本語"));
  add("es", QStringLiteral("Español"));
  return list;
}

QString Preferences::appVersion() const
{
  return QCoreApplication::applicationVersion();
}

QString Preferences::qtVersion() const
{
  return QString::fromLatin1(qVersion());
}

QString Preferences::osName() const
{
  const QString name = QSysInfo::prettyProductName();
  return name.isEmpty() ? QStringLiteral("Unknown") : name;
}

QString Preferences::kernelVersion() const
{
  const QString kernel = QSysInfo::kernelVersion();
  return kernel.isEmpty() ? QStringLiteral("Unknown") : kernel;
}

QString Preferences::desktopEnvironment() const
{
  const QString raw = qEnvironmentVariable("XDG_CURRENT_DESKTOP");
  const QStringList parts = raw.split(QLatin1Char(':'), Qt::SkipEmptyParts);
  for (const QString& part : parts) {
    if (part.compare(QLatin1String("KDE"), Qt::CaseInsensitive) == 0)
      return QStringLiteral("KDE Plasma");
    if (part.compare(QLatin1String("GNOME"), Qt::CaseInsensitive) == 0)
      return QStringLiteral("GNOME");
    if (part.compare(QLatin1String("XFCE"), Qt::CaseInsensitive) == 0)
      return QStringLiteral("XFCE");
    if (part.compare(QLatin1String("X-Cinnamon"), Qt::CaseInsensitive) == 0)
      return QStringLiteral("Cinnamon");
    if (part.compare(QLatin1String("sway"), Qt::CaseInsensitive) == 0)
      return QStringLiteral("Sway");
  }
  return parts.isEmpty() ? QStringLiteral("Unknown") : parts.first();
}

void Preferences::setLanguage(const QString& language)
{
  const QString next = normaliseLanguage(language);
  if (next == language_) {
    return;
  }
  language_ = next;
  settings_.setValue(kLanguage, language_);
  installTranslator(language_);
  QLocale::setDefault(QLocale(language_));
  emit languageChanged();
}

void Preferences::setAccent(const QString& accent)
{
  const QString next = normaliseAccent(accent);
  if (next == accent_) {
    return;
  }
  accent_ = next;
  settings_.setValue(kAccent, accent_);
  emit accentChanged();
}

void Preferences::setReduceMotion(bool reduce)
{
  if (reduce == reduceMotion_) {
    return;
  }
  reduceMotion_ = reduce;
  settings_.setValue(kReduceMotion, reduceMotion_);
  emit reduceMotionChanged();
}

void Preferences::setTheme(const QString& theme)
{
  const QString next = normaliseTheme(theme);
  if (next == theme_) {
    return;
  }
  theme_ = next;
  settings_.setValue(kTheme, theme_);
  emit themeChanged();
}

void Preferences::setTransparency(qreal opacity)
{
  const qreal next = qBound<qreal>(0.55, opacity, 1.0);
  if (qFuzzyCompare(next, transparency_)) {
    return;
  }
  transparency_ = next;
  settings_.setValue(kTransparency, transparency_);
  emit transparencyChanged();
}

void Preferences::setStartTab(const QString& tab)
{
  const QString next = normaliseTab(tab);
  if (next == startTab_) {
    return;
  }
  startTab_ = next;
  settings_.setValue(kStartTab, startTab_);
  emit startTabChanged();
}

void Preferences::reset()
{
  setLanguage(QStringLiteral("en"));
  setAccent(QStringLiteral("lime"));
  setReduceMotion(false);
  setTheme(QStringLiteral("dark"));
  setTransparency(1.0);
  setStartTab(QStringLiteral("home"));
}

void Preferences::installTranslator(const QString& language)
{
  if (translator_) {
    QCoreApplication::removeTranslator(translator_);
    delete translator_;
    translator_ = nullptr;
  }

  if (language == QLatin1String("en")) {
    return; // English is the source language.
  }

  auto* translator = new QTranslator(this);
  const QString path = QStringLiteral(":/i18n/sonora_%1.qm").arg(language);
  if (translator->load(path)) {
    QCoreApplication::installTranslator(translator);
    translator_ = translator;
  } else {
    qWarning("Preferences: could not load translation %s", qPrintable(path));
    delete translator;
  }
}
