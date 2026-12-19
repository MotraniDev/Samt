using System.Globalization;
using System.Text.Json;
using System.Text.Json.Serialization;
using Samt.Core.Calculation;
using Samt.Core.Domain;
using Samt.Core.Locations;
using Samt.Core.Notifications;
using Samt.Core.Storage;
using Samt.Core.Time;

var root = FindRepoRoot();
var outDir = Path.Combine(root, "testdata", "parity");
Directory.CreateDirectory(outDir);

var jsonOptions = new JsonSerializerOptions
{
    WriteIndented = true,
    PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
    DefaultIgnoreCondition = JsonIgnoreCondition.WhenWritingNull
};
jsonOptions.Converters.Add(new JsonStringEnumConverter());

ExportPrayerSchedules(outDir, jsonOptions);
ExportNotificationPlanner(outDir, jsonOptions);
ExportTimelineAndExtras(outDir, jsonOptions);
ExportSettingsRoundtrip(outDir, jsonOptions);

Console.WriteLine($"Exported parity fixtures to {outDir}");

static void ExportPrayerSchedules(string outDir, JsonSerializerOptions options)
{
    var engine = new PrayerEngine();
    var cases = new List<object>();

    void AddCase(string name, DateOnly date, LocationProfile loc, CalculationProfile prof)
    {
        var tz = KnownLocations.ResolveTimeZone(loc.TimeZoneId);
        var schedule = engine.Calculate(date, loc, prof, tz);
        cases.Add(new
        {
            name,
            date = date.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture),
            location = new
            {
                id = loc.Id,
                displayName = loc.DisplayName,
                latitude = loc.Latitude,
                longitude = loc.Longitude,
                timeZoneId = loc.TimeZoneId,
                ianaTimeZoneId = KnownLocations.ToIanaTimeZoneId(loc.TimeZoneId, loc.CountryCode),
                countryCode = loc.CountryCode,
                fridayTimeMode = loc.FridayTimeMode.ToString(),
                fixedFridayLocalTime = loc.FixedFridayLocalTime?.ToString("HH:mm:ss", CultureInfo.InvariantCulture),
                suppressDhuhrNotificationsOnFriday = loc.SuppressDhuhrNotificationsOnFriday,
                altitudeMeters = loc.AltitudeMeters
            },
            profile = new
            {
                id = prof.Id,
                displayName = prof.DisplayName,
                fajrAngleDegrees = prof.FajrAngleDegrees,
                maghrib = new
                {
                    kind = prof.Maghrib.Kind.ToString(),
                    angleDegrees = prof.Maghrib.AngleDegrees,
                    minutesAfter = prof.Maghrib.MinutesAfter
                },
                isha = new
                {
                    kind = prof.Isha.Kind.ToString(),
                    angleDegrees = prof.Isha.AngleDegrees,
                    minutesAfter = prof.Isha.MinutesAfter
                },
                asrMadhab = prof.AsrMadhab.ToString(),
                highLatitudeRule = prof.HighLatitudeRule.ToString(),
                roundMode = prof.RoundMode.ToString(),
                altitudeMeters = prof.AltitudeMeters,
                imsakOffsetMinutes = prof.ImsakOffsetMinutes,
                minuteAdjustments = prof.MinuteAdjustments.ToDictionary(kv => kv.Key.ToString(), kv => kv.Value)
            },
            rawTimes = FormatTimes(schedule.RawTimes),
            times = FormatTimes(schedule.Times)
        });
    }

    var kennadsa = KnownLocations.Kennadsa;
    var sampleDate = new DateOnly(2025, 1, 15);
    var summerDate = new DateOnly(2025, 6, 21);

    // 1. All 6 presets on Kennadsa (winter + summer)
    foreach (var preset in CalculationMethods.AllPresets)
    {
        AddCase($"preset-{preset.Id}-winter", sampleDate, kennadsa, preset);
        AddCase($"preset-{preset.Id}-summer", summerDate, kennadsa, preset);
    }

    // 2. Custom profile with MinutesAfter Maghrib and Angle Isha + adjustments + imsak
    var custom = CalculationMethods.Custom(
        fajrAngle: 17.5,
        maghrib: TwilightRule.MinutesAfterReference(4),
        isha: TwilightRule.Angle(16.0),
        asr: AsrMadhab.Hanafi,
        highLatitude: HighLatitudeRule.MiddleOfTheNight,
        adjustments: new Dictionary<PrayerEvent, int>
        {
            [PrayerEvent.Fajr] = -2,
            [PrayerEvent.Dhuhr] = 3,
            [PrayerEvent.Maghrib] = 1,
            [PrayerEvent.Isha] = -1
        },
        imsakOffsetMinutes: 15);
    AddCase("custom-minutes-after-maghrib-hanafi", sampleDate, kennadsa, custom);

    // 3. Asr Hanafi vs Standard
    AddCase("asr-hanafi-algeria", sampleDate, kennadsa, CalculationMethods.Algeria.WithAsr(AsrMadhab.Hanafi));
    AddCase("asr-hanafi-summer", summerDate, kennadsa, CalculationMethods.Algeria.WithAsr(AsrMadhab.Hanafi));

    // 4. All 4 HighLatitudeRule values at Oslo and Reykjavik (summer + winter)
    var oslo = new LocationProfile
    {
        Id = Guid.Parse("10000000-0000-4000-8000-000000000001"),
        DisplayName = "Oslo",
        Latitude = 59.9139,
        Longitude = 10.7522,
        TimeZoneId = "Europe/Oslo",
        CountryCode = "NO"
    };
    var reykjavik = new LocationProfile
    {
        Id = Guid.Parse("10000000-0000-4000-8000-000000000002"),
        DisplayName = "Reykjavik",
        Latitude = 64.1466,
        Longitude = -21.9426,
        TimeZoneId = "Atlantic/Reykjavik",
        CountryCode = "IS"
    };
    foreach (var rule in Enum.GetValues<HighLatitudeRule>())
    {
        AddCase($"oslo-june-{rule}", new DateOnly(2025, 6, 21), oslo, CalculationMethods.MuslimWorldLeague.WithHighLatitude(rule));
        AddCase($"oslo-dec-{rule}", new DateOnly(2025, 12, 21), oslo, CalculationMethods.MuslimWorldLeague.WithHighLatitude(rule));
        AddCase($"reykjavik-june-{rule}", new DateOnly(2025, 6, 21), reykjavik, CalculationMethods.MuslimWorldLeague.WithHighLatitude(rule));
    }

    // 5. DST transitions: Europe/Paris and America/New_York
    var paris = new LocationProfile
    {
        Id = Guid.Parse("10000000-0000-4000-8000-000000000003"),
        DisplayName = "Paris",
        Latitude = 48.8566,
        Longitude = 2.3522,
        TimeZoneId = "Europe/Paris",
        CountryCode = "FR"
    };
    foreach (var d in new[]
             {
                 new DateOnly(2025, 3, 29),
                 new DateOnly(2025, 3, 30),
                 new DateOnly(2025, 3, 31),
                 new DateOnly(2025, 10, 25),
                 new DateOnly(2025, 10, 26),
                 new DateOnly(2025, 10, 27)
             })
    {
        AddCase($"dst-paris-{d:yyyy-MM-dd}", d, paris, CalculationMethods.MuslimWorldLeague);
    }

    var nyc = new LocationProfile
    {
        Id = Guid.Parse("10000000-0000-4000-8000-000000000004"),
        DisplayName = "New York",
        Latitude = 40.7128,
        Longitude = -74.0060,
        TimeZoneId = "America/New_York",
        CountryCode = "US"
    };
    foreach (var d in new[]
             {
                 new DateOnly(2025, 3, 8),
                 new DateOnly(2025, 3, 9),
                 new DateOnly(2025, 11, 1),
                 new DateOnly(2025, 11, 2)
             })
    {
        AddCase($"dst-nyc-{d:yyyy-MM-dd}", d, nyc, CalculationMethods.Isna);
    }

    // 6. Round modes + altitude
    var highAltLoc = new LocationProfile
    {
        Id = Guid.Parse("10000000-0000-4000-8000-000000000005"),
        DisplayName = "High Alt Kennadsa",
        Latitude = kennadsa.Latitude,
        Longitude = kennadsa.Longitude,
        TimeZoneId = kennadsa.TimeZoneId,
        CountryCode = "DZ",
        AltitudeMeters = 800
    };
    foreach (var round in Enum.GetValues<RoundMode>())
    {
        var p = new CalculationProfile
        {
            Id = "algeria",
            DisplayName = "Algeria",
            FajrAngleDegrees = 18,
            Maghrib = TwilightRule.Sunset(),
            Isha = TwilightRule.Angle(17),
            AsrMadhab = AsrMadhab.Standard,
            HighLatitudeRule = HighLatitudeRule.AngleBased,
            RoundMode = round,
            ImsakOffsetMinutes = 10
        };
        AddCase($"round-{round}-alt800", sampleDate, highAltLoc, p);
    }

    // 7. Friday cases (FollowDhuhr vs FixedTime)
    var friday = new DateOnly(2025, 1, 17);
    var fridayFixed = new LocationProfile
    {
        Id = kennadsa.Id,
        DisplayName = kennadsa.DisplayName,
        Latitude = kennadsa.Latitude,
        Longitude = kennadsa.Longitude,
        TimeZoneId = kennadsa.TimeZoneId,
        CountryCode = "DZ",
        FridayTimeMode = FridayTimeMode.FixedTime,
        FixedFridayLocalTime = new TimeOnly(13, 15, 0)
    };
    AddCase("friday-follow-dhuhr", friday, kennadsa, CalculationMethods.Algeria);
    AddCase("friday-fixed-1315", friday, fridayFixed, CalculationMethods.Algeria);

    File.WriteAllText(
        Path.Combine(outDir, "prayer-schedules.json"),
        JsonSerializer.Serialize(new { cases }, options));
}

static void ExportNotificationPlanner(string outDir, JsonSerializerOptions options)
{
    var engine = new PrayerEngine();
    var planner = new NotificationPlanner();
    var kennadsa = KnownLocations.Kennadsa;
    var weekday = new DateOnly(2025, 1, 15); // Wednesday
    var friday = new DateOnly(2025, 1, 17);  // Friday
    var fridayFixed = new LocationProfile
    {
        Id = kennadsa.Id,
        DisplayName = kennadsa.DisplayName,
        Latitude = kennadsa.Latitude,
        Longitude = kennadsa.Longitude,
        TimeZoneId = kennadsa.TimeZoneId,
        CountryCode = "DZ",
        FridayTimeMode = FridayTimeMode.FixedTime,
        FixedFridayLocalTime = new TimeOnly(13, 15, 0)
    };

    var weekdaySchedule = engine.Calculate(weekday, kennadsa, CalculationMethods.Algeria);
    var fridayFollowSchedule = engine.Calculate(friday, kennadsa, CalculationMethods.Algeria);
    var fridayFixedSchedule = engine.Calculate(friday, fridayFixed, CalculationMethods.Algeria);

    var defaultRules = SettingsJson.CreateDefaultNotificationRules();
    var disabledFajrRules = NotificationRulesComposer.Compose(
        generalBeforeMinutes: 15,
        beforeExceptions: new Dictionary<PrayerEvent, int?>
        {
            [PrayerEvent.Fajr] = null
        },
        beforeEnabledPrayers: new HashSet<PrayerEvent>(NotificationRulesComposer.FiveDaily),
        startEnabledPrayers: new HashSet<PrayerEvent>(NotificationRulesComposer.FiveDaily),
        beforeChannels: NotificationChannel.WindowsToast | NotificationChannel.Overlay,
        startChannels: NotificationChannel.All);

    var emptyTargetFallbackRules = new[]
    {
        new NotificationRule
        {
            Id = Guid.Parse("d0000001-0000-4000-8000-000000000001"),
            Kind = NotificationEventKind.BeforePrayer,
            TargetPrayers = [],
            OffsetMinutes = 20,
            Channels = NotificationChannel.WindowsToast,
            Enabled = true
        },
        new NotificationRule
        {
            Id = Guid.Parse("d0000002-0000-4000-8000-000000000002"),
            Kind = NotificationEventKind.BeforePrayer,
            TargetPrayers = [PrayerEvent.Asr],
            OffsetMinutes = 0,
            Channels = NotificationChannel.WindowsToast,
            Enabled = false
        },
        new NotificationRule
        {
            Id = Guid.Parse("d0000003-0000-4000-8000-000000000003"),
            Kind = NotificationEventKind.PrayerStart,
            TargetPrayers = [],
            Channels = NotificationChannel.All,
            Enabled = true
        }
    };

    object MapPlanned(PlannedNotification n) => new
    {
        id = n.Id,
        fireAt = n.FireAt.ToString("yyyy-MM-ddTHH:mm:sszzz", CultureInfo.InvariantCulture),
        kind = n.Kind.ToString(),
        prayer = n.Prayer.ToString(),
        channels = n.Channels.ToString(),
        offsetMinutes = n.OffsetMinutes,
        fireAtDisplayTime = n.FireAtDisplayTime
    };

    object MakePlanCase(
        string name,
        PrayerSchedule schedule,
        IReadOnlyList<NotificationRule> rules,
        string nowIso,
        bool suppressDhuhrOnFriday)
    {
        var now = DateTimeOffset.Parse(nowIso, CultureInfo.InvariantCulture);
        var planned = planner.Plan(schedule, rules, now, suppressDhuhrOnFriday);
        return new
        {
            name,
            date = schedule.Date.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture),
            now = nowIso,
            suppressDhuhrOnFriday,
            scheduleTimes = FormatTimes(schedule.Times),
            rulesJson = JsonSerializer.SerializeToElement(rules, SettingsJson.Options),
            expected = planned.Select(MapPlanned).ToList()
        };
    }

    object MakeMissedCase(
        string name,
        PrayerSchedule schedule,
        IReadOnlyList<NotificationRule> rules,
        string sinceIso,
        string nowIso,
        int lateGraceSeconds,
        bool suppressDhuhrOnFriday)
    {
        var since = DateTimeOffset.Parse(sinceIso, CultureInfo.InvariantCulture);
        var now = DateTimeOffset.Parse(nowIso, CultureInfo.InvariantCulture);
        var missed = planner.PlanMissed(
            schedule,
            rules,
            now,
            since,
            TimeSpan.FromSeconds(lateGraceSeconds),
            suppressDhuhrOnFriday);
        return new
        {
            name,
            date = schedule.Date.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture),
            since = sinceIso,
            now = nowIso,
            lateGraceSeconds,
            suppressDhuhrOnFriday,
            scheduleTimes = FormatTimes(schedule.Times),
            rulesJson = JsonSerializer.SerializeToElement(rules, SettingsJson.Options),
            expected = missed.Select(MapPlanned).ToList()
        };
    }

    var planCases = new[]
    {
        MakePlanCase("weekday-default-start-of-day", weekdaySchedule, defaultRules, "2025-01-15T00:00:00+01:00", true),
        MakePlanCase("weekday-default-midday", weekdaySchedule, defaultRules, "2025-01-15T13:00:00+01:00", true),
        MakePlanCase("weekday-disabled-fajr-exception", weekdaySchedule, disabledFajrRules, "2025-01-15T00:00:00+01:00", true),
        MakePlanCase("friday-follow-suppress", fridayFollowSchedule, defaultRules, "2025-01-17T00:00:00+01:00", true),
        MakePlanCase("friday-follow-nosuppress", fridayFollowSchedule, defaultRules, "2025-01-17T00:00:00+01:00", false),
        MakePlanCase("friday-fixed-suppress", fridayFixedSchedule, defaultRules, "2025-01-17T00:00:00+01:00", true),
        MakePlanCase("empty-targets-and-disabled-asr", weekdaySchedule, emptyTargetFallbackRules, "2025-01-15T00:00:00+01:00", true)
    };

    var missedCases = new[]
    {
        MakeMissedCase("missed-morning-and-dhuhr", weekdaySchedule, defaultRules, "2025-01-15T05:00:00+01:00", "2025-01-15T14:00:00+01:00", 120, true),
        MakeMissedCase("missed-within-grace-excluded", weekdaySchedule, defaultRules, "2025-01-15T12:00:00+01:00", weekdaySchedule.Dhuhr.AddSeconds(90).ToString("yyyy-MM-ddTHH:mm:sszzz", CultureInfo.InvariantCulture), 120, true),
        MakeMissedCase("missed-exactly-at-upper-included", weekdaySchedule, defaultRules, "2025-01-15T12:00:00+01:00", weekdaySchedule.Dhuhr.AddSeconds(120).ToString("yyyy-MM-ddTHH:mm:sszzz", CultureInfo.InvariantCulture), 120, true),
        MakeMissedCase("missed-upper-before-since", weekdaySchedule, defaultRules, "2025-01-15T14:00:00+01:00", "2025-01-15T14:01:00+01:00", 120, true)
    };

    var parsedDefault = NotificationRulesComposer.Parse(defaultRules);
    var parsedDisabledFajr = NotificationRulesComposer.Parse(disabledFajrRules);

    var payload = new
    {
        planCases,
        missedCases,
        composerParse = new[]
        {
            new
            {
                name = "default-rules",
                rulesJson = JsonSerializer.SerializeToElement(defaultRules, SettingsJson.Options),
                generalBeforeMinutes = parsedDefault.GeneralBeforeMinutes,
                beforeAlertsEnabled = parsedDefault.BeforeAlertsEnabled,
                startAlertsEnabled = parsedDefault.StartAlertsEnabled,
                beforeChannels = parsedDefault.BeforeChannels.ToString(),
                startChannels = parsedDefault.StartChannels.ToString(),
                beforeEnabledPrayers = parsedDefault.BeforeEnabledPrayers.OrderBy(p => p).Select(p => p.ToString()).ToList(),
                startEnabledPrayers = parsedDefault.StartEnabledPrayers.OrderBy(p => p).Select(p => p.ToString()).ToList(),
                beforeExceptions = parsedDefault.BeforeExceptions.OrderBy(kv => kv.Key).ToDictionary(kv => kv.Key.ToString(), kv => kv.Value)
            },
            new
            {
                name = "disabled-fajr",
                rulesJson = JsonSerializer.SerializeToElement(disabledFajrRules, SettingsJson.Options),
                generalBeforeMinutes = parsedDisabledFajr.GeneralBeforeMinutes,
                beforeAlertsEnabled = parsedDisabledFajr.BeforeAlertsEnabled,
                startAlertsEnabled = parsedDisabledFajr.StartAlertsEnabled,
                beforeChannels = parsedDisabledFajr.BeforeChannels.ToString(),
                startChannels = parsedDisabledFajr.StartChannels.ToString(),
                beforeEnabledPrayers = parsedDisabledFajr.BeforeEnabledPrayers.OrderBy(p => p).Select(p => p.ToString()).ToList(),
                startEnabledPrayers = parsedDisabledFajr.StartEnabledPrayers.OrderBy(p => p).Select(p => p.ToString()).ToList(),
                beforeExceptions = parsedDisabledFajr.BeforeExceptions.OrderBy(kv => kv.Key).ToDictionary(kv => kv.Key.ToString(), kv => kv.Value)
            }
        }
    };

    File.WriteAllText(
        Path.Combine(outDir, "notification-planner.json"),
        JsonSerializer.Serialize(payload, options));
}

static void ExportTimelineAndExtras(string outDir, JsonSerializerOptions options)
{
    var engine = new PrayerEngine();
    var kennadsa = KnownLocations.Kennadsa;
    var weekday = new DateOnly(2025, 1, 15);
    var friday = new DateOnly(2025, 1, 17);
    var fridayFixed = new LocationProfile
    {
        Id = kennadsa.Id,
        DisplayName = kennadsa.DisplayName,
        Latitude = kennadsa.Latitude,
        Longitude = kennadsa.Longitude,
        TimeZoneId = kennadsa.TimeZoneId,
        CountryCode = "DZ",
        FridayTimeMode = FridayTimeMode.FixedTime,
        FixedFridayLocalTime = new TimeOnly(13, 15, 0)
    };

    var weekdaySched = engine.Calculate(weekday, kennadsa, CalculationMethods.Algeria);
    var fridaySched = engine.Calculate(friday, fridayFixed, CalculationMethods.Algeria);

    object MakeTimelineCase(string name, PrayerSchedule sched, string nowIso)
    {
        var now = DateTimeOffset.Parse(nowIso, CultureInfo.InvariantCulture);
        var next = PrayerTimeline.GetNext(sched, now);
        return new
        {
            name,
            date = sched.Date.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture),
            now = nowIso,
            scheduleTimes = FormatTimes(sched.Times),
            expectedEvent = next?.Event.ToString(),
            expectedTime = next?.Time.ToString("yyyy-MM-ddTHH:mm:sszzz", CultureInfo.InvariantCulture),
            expectedRemainingSeconds = next is null ? (long?)null : (long)next.Remaining.TotalSeconds,
            expectedCountdown = next is null ? null : PrayerTimeline.FormatCountdown(next.Remaining),
            expectedCountdownHms = next is null ? null : PrayerTimeline.FormatCountdownHms(next.Remaining)
        };
    }

    var timelineCases = new[]
    {
        MakeTimelineCase("before-fajr", weekdaySched, "2025-01-15T04:00:00+01:00"),
        MakeTimelineCase("midday-before-asr", weekdaySched, "2025-01-15T14:15:30+01:00"),
        MakeTimelineCase("exact-prayer-skipped", weekdaySched, weekdaySched.Asr.ToString("yyyy-MM-ddTHH:mm:sszzz", CultureInfo.InvariantCulture)),
        MakeTimelineCase("friday-prefers-jumuah-over-dhuhr", fridaySched, "2025-01-17T12:00:00+01:00"),
        MakeTimelineCase("after-isha-null", weekdaySched, "2025-01-15T22:00:00+01:00")
    };

    var hijriCases = new List<object>();
    var start = new DateOnly(2024, 1, 1);
    var end = new DateOnly(2027, 12, 31);
    var offsets = new[] { -3, -1, 0, 1, 3 };
    for (var d = start; d <= end; d = d.AddDays(10))
    {
        foreach (var off in offsets)
        {
            var h = HijriConverter.FromGregorian(d, off);
            var back = HijriConverter.ToGregorian(h, off);
            hijriCases.Add(new
            {
                gregorian = d.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture),
                dayOffset = off,
                hijriYear = h.Year,
                hijriMonth = h.Month,
                hijriDay = h.Day,
                isRamadan = h.IsRamadan,
                roundTripGregorian = back.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture),
                daysInMonth = HijriConverter.GetDaysInMonth(h.Year, h.Month)
            });
        }
    }

    // Also include consecutive month boundary days around Ramadan/Shawwal 2025 & 2026
    for (var i = 0; i < 60; i++)
    {
        var d = new DateOnly(2025, 2, 20).AddDays(i);
        var h = HijriConverter.FromGregorian(d, 0);
        hijriCases.Add(new
        {
            gregorian = d.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture),
            dayOffset = 0,
            hijriYear = h.Year,
            hijriMonth = h.Month,
            hijriDay = h.Day,
            isRamadan = h.IsRamadan,
            roundTripGregorian = HijriConverter.ToGregorian(h, 0).ToString("yyyy-MM-dd", CultureInfo.InvariantCulture),
            daysInMonth = HijriConverter.GetDaysInMonth(h.Year, h.Month)
        });
    }

    var qiblaPoints = new (string Name, double Lat, double Lon)[]
    {
        ("Kennadsa", KnownLocations.Kennadsa.Latitude, KnownLocations.Kennadsa.Longitude),
        ("Algiers", KnownLocations.Algiers.Latitude, KnownLocations.Algiers.Longitude),
        ("London", 51.5074, -0.1278),
        ("NewYork", 40.7128, -74.0060),
        ("Tokyo", 35.6762, 139.6503),
        ("AtKaaba", QiblaCalculator.KaabaLatitude, QiblaCalculator.KaabaLongitude)
    };
    var qiblaCases = qiblaPoints.Select(p =>
    {
        var info = QiblaCalculator.Calculate(p.Lat, p.Lon);
        return new
        {
            name = p.Name,
            latitude = p.Lat,
            longitude = p.Lon,
            bearingDegrees = info.BearingDegrees,
            distanceKm = info.DistanceKm,
            isAtKaaba = info.IsAtKaaba,
            compassOctantKey = QiblaCalculator.CompassOctantKey(info.BearingDegrees)
        };
    }).ToList();

    File.WriteAllText(
        Path.Combine(outDir, "timeline-and-extras.json"),
        JsonSerializer.Serialize(new { timelineCases, hijriCases, qiblaCases }, options));
}

static void ExportSettingsRoundtrip(string outDir, JsonSerializerOptions options)
{
    var defaults = SettingsJson.CreateDefault();
    var defaultJson = SettingsJson.Serialize(defaults);

    var richInput = """
    {
      "schemaVersion": 1,
      "language": "ar",
      "theme": "system",
      "activeLocationId": "99999999-9999-4999-8999-999999999999",
      "activeCalculationProfileId": "",
      "asrMadhab": "Hanafi",
      "autoStartEnabled": true,
      "showMissedAlertOnResume": false,
      "autoCheckUpdates": false,
      "adhkarRemindersEnabled": true,
      "adhkarMorningEnabled": true,
      "adhkarEveningEnabled": false,
      "adhkarAfterPrayerEnabled": true,
      "adhkarSleepEnabled": true,
      "adhkarMorningTime": "5:30",
      "adhkarEveningTime": "bad-time",
      "adhkarSleepTime": "23:15",
      "adhkarAfterPrayerDelayMinutes": 999,
      "adhkarAutoAdvanceEnabled": false,
      "windowOpacity": 0.1,
      "setupWizardCompleted": true,
      "hijriDayOffset": 99,
      "calendarCountryOverride": "  dz ",
      "specialDayRemindersEnabled": true,
      "specialDayIslamicSetEnabled": true,
      "specialDayCountrySetEnabled": false,
      "specialDayReminderTime": "08:30",
      "specialDayMutedIds": [" islamic.eid_fitr ", "ISLAMIC.EID_FITR", ""],
      "calendarPrimaryMode": "Gregorian",
      "calendarReminderDelivery": "WindowsNotification, SilentWindow",
      "userCalendarReminders": [
        {
          "id": "e1111111-1111-4111-8111-111111111111",
          "title": "  موعد عائلي  ",
          "note": "ملاحظة تجريبية",
          "civilDate": "2026-12-25",
          "time": "10:00",
          "repeatCount": 3,
          "intervalMinutes": 0,
          "enabled": true,
          "googleEventId": "evt_123",
          "localUpdatedUtc": "2026-12-01T12:00:00+00:00"
        }
      ],
      "googleCalendarLink": {
        "isLinked": true,
        "accountEmail": "user@example.com",
        "calendarId": "samt_cal_1",
        "lastSyncUtc": "2026-12-10T09:00:00+00:00",
        "lastSyncSucceeded": true,
        "lastSyncMessage": "Synced 1 event",
        "lastSkippedCount": 0
      },
      "calendarSyncTombstones": [
        {
          "reminderId": "e2222222-2222-4222-8222-222222222222",
          "googleEventId": "evt_deleted",
          "deletedUtc": "2026-12-05T08:00:00+00:00"
        }
      ],
      "locations": [
        {
          "id": "a1111111-1111-4111-8111-111111111111",
          "displayName": "القنادسة / Kennadsa",
          "latitude": 31.5569,
          "longitude": -2.4181,
          "timeZoneId": "W. Central Africa Standard Time",
          "source": "CitySeed",
          "countryCode": "dz",
          "fridayTimeMode": "FixedTime",
          "fixedFridayLocalTime": "13:15:00",
          "suppressDhuhrNotificationsOnFriday": true
        }
      ],
      "notificationRules": [
        {
          "id": "b1111111-1111-4111-8111-111111111111",
          "kind": "PrayerStart",
          "targetPrayers": ["Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"],
          "channels": "WindowsToast",
          "enabled": true
        },
        {
          "id": "b2222222-2222-4222-8222-222222222222",
          "kind": "BeforePrayer",
          "targetPrayers": ["Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"],
          "offsetMinutes": 15,
          "channels": "WindowsToast",
          "enabled": true
        }
      ],
      "defaultAudio": {
        "source": "WindowsDefault",
        "loop": false
      },
      "defaultOverlay": {
        "enabled": true,
        "entryEdge": "Bottom",
        "animationDuration": "00:00:00.2800000",
        "postAudioHold": "00:00:05",
        "opacity": 0.94
      },
      "adhanSoundId": "",
      "preAlertSoundId": "phrase-takbir",
      "userSounds": [],
      "minuteAdjustments": {
        "fajr": 2,
        "asr": 0,
        "maghrib": -500,
        "unknownPrayer": 4
      }
    }
    """;

    var normalized = SettingsJson.Deserialize(richInput);
    var normalizedJson = SettingsJson.Serialize(normalized);

    var payload = new
    {
        defaultSettings = JsonSerializer.Deserialize<JsonElement>(defaultJson),
        richInput = JsonSerializer.Deserialize<JsonElement>(richInput),
        richNormalized = JsonSerializer.Deserialize<JsonElement>(normalizedJson)
    };

    File.WriteAllText(
        Path.Combine(outDir, "settings-roundtrip.json"),
        JsonSerializer.Serialize(payload, options));
}

static Dictionary<string, string> FormatTimes(IReadOnlyDictionary<PrayerEvent, DateTimeOffset> times)
    => times
        .OrderBy(kv => kv.Key)
        .ToDictionary(
            kv => kv.Key.ToString(),
            kv => kv.Value.ToString("yyyy-MM-ddTHH:mm:sszzz", CultureInfo.InvariantCulture));

static string FindRepoRoot()
{
    var dir = new DirectoryInfo(AppContext.BaseDirectory);
    while (dir is not null)
    {
        if (File.Exists(Path.Combine(dir.FullName, "Samt.sln")))
        {
            return dir.FullName;
        }

        dir = dir.Parent;
    }

    return Directory.GetCurrentDirectory();
}
