// Sonora — interface preferences (language, accent, motion, start tab).
//
// The audio engine keeps its own JSON configuration; this object only owns the
// Qt-side presentation settings and the QTranslator. It is registered as a QML
// singleton (`io.sonora.core` / `Preferences`) before the QML engine loads, so
// the saved language is active on the very first frame.

#pragma once

#include <QColor>
#include <QObject>
#include <QSettings>
#include <QString>
#include <QVariant>
#include <QVariantList>

class QTranslator;

class Preferences final : public QObject
{
  Q_OBJECT
  Q_PROPERTY(QString language READ language WRITE setLanguage NOTIFY languageChanged)
  Q_PROPERTY(QString accent READ accent WRITE setAccent NOTIFY accentChanged)
  Q_PROPERTY(QColor accentColor READ accentColor NOTIFY accentChanged)
  Q_PROPERTY(bool reduceMotion READ reduceMotion WRITE setReduceMotion NOTIFY
               reduceMotionChanged)
  Q_PROPERTY(QString theme READ theme WRITE setTheme NOTIFY themeChanged)
  Q_PROPERTY(qreal transparency READ transparency WRITE setTransparency NOTIFY
               transparencyChanged)
  Q_PROPERTY(QString startTab READ startTab WRITE setStartTab NOTIFY startTabChanged)
  Q_PROPERTY(QVariantList languages READ languages CONSTANT)
  Q_PROPERTY(QString appVersion READ appVersion CONSTANT)
  Q_PROPERTY(QString platform READ platform CONSTANT)
  Q_PROPERTY(QString qtVersion READ qtVersion CONSTANT)
  Q_PROPERTY(QString osName READ osName CONSTANT)
  Q_PROPERTY(QString kernelVersion READ kernelVersion CONSTANT)
  Q_PROPERTY(QString desktopEnvironment READ desktopEnvironment CONSTANT)

public:
  explicit Preferences(QObject* parent = nullptr);
  ~Preferences() override;

  QString language() const { return language_; }
  QString accent() const { return accent_; }
  QColor accentColor() const;
  bool reduceMotion() const { return reduceMotion_; }
  QString theme() const { return theme_; }
  qreal transparency() const { return transparency_; }
  QString startTab() const { return startTab_; }
  QVariantList languages() const;
  QString appVersion() const;
  QString platform() const { return platform_; }
  QString qtVersion() const;
  QString osName() const;
  QString kernelVersion() const;
  QString desktopEnvironment() const;

  void setLanguage(const QString& language);
  void setAccent(const QString& accent);
  void setReduceMotion(bool reduce);
  void setTheme(const QString& theme);
  void setTransparency(qreal opacity);
  void setStartTab(const QString& tab);

  Q_INVOKABLE void reset();

signals:
  void languageChanged();
  void accentChanged();
  void reduceMotionChanged();
  void themeChanged();
  void transparencyChanged();
  void startTabChanged();

private:
  void installTranslator(const QString& language);
  void persist();

  QSettings settings_;
  QTranslator* translator_ = nullptr;
  QString language_;
  QString accent_;
  bool reduceMotion_ = false;
  QString theme_;
  qreal transparency_ = 1.0;
  QString startTab_;
  QString platform_;

  static QString detectLanguage();
  static QString normaliseLanguage(const QString& code);
  static QString normaliseAccent(const QString& accent);
  static QString normaliseTheme(const QString& theme);
  static QString normaliseTab(const QString& tab);
};
