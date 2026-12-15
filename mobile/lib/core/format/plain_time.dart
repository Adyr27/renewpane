import 'package:flutter/material.dart';

/// Formats 24-hour "HH:MM" into 12-hour AM/PM (e.g. "22:00" -> "10:00 PM").
String formatPlain12hFrom24(String? hhmm, {String fallback = 'Off'}) {
  if (hhmm == null || hhmm.trim().isEmpty) return fallback;
  final parts = hhmm.trim().split(':');
  if (parts.length != 2) return fallback;
  final hour = int.tryParse(parts[0]);
  final minute = int.tryParse(parts[1]);
  if (hour == null || minute == null || hour < 0 || hour > 23 || minute < 0 || minute > 59) {
    return fallback;
  }
  return formatTimeOfDay12h(TimeOfDay(hour: hour, minute: minute));
}

String formatTimeOfDay12h(TimeOfDay time) {
  final period = time.hour >= 12 ? 'PM' : 'AM';
  final hour12 = time.hour % 12 == 0 ? 12 : time.hour % 12;
  final minPadded = time.minute.toString().padLeft(2, '0');
  return '$hour12:$minPadded $period';
}

String formatTimeOfDay24h(TimeOfDay time) {
  final h = time.hour.toString().padLeft(2, '0');
  final m = time.minute.toString().padLeft(2, '0');
  return '$h:$m';
}

TimeOfDay? parseTimeOfDay24h(String? hhmm) {
  if (hhmm == null || hhmm.trim().isEmpty) return null;
  final parts = hhmm.trim().split(':');
  if (parts.length != 2) return null;
  final hour = int.tryParse(parts[0]);
  final minute = int.tryParse(parts[1]);
  if (hour == null || minute == null || hour < 0 || hour > 23 || minute < 0 || minute > 59) {
    return null;
  }
  return TimeOfDay(hour: hour, minute: minute);
}

String todayIsoDate([DateTime? now]) {
  final d = now ?? DateTime.now();
  final y = d.year.toString().padLeft(4, '0');
  final m = d.month.toString().padLeft(2, '0');
  final day = d.day.toString().padLeft(2, '0');
  return '$y-$m-$day';
}

String formatLocalDateTimeIso([DateTime? now]) {
  final d = now ?? DateTime.now();
  final date = todayIsoDate(d);
  final h = d.hour.toString().padLeft(2, '0');
  final m = d.minute.toString().padLeft(2, '0');
  final s = d.second.toString().padLeft(2, '0');
  return '${date}T$h:$m:$s';
}

String formatPlainDate(DateTime date) {
  const months = [
    'Jan',
    'Feb',
    'Mar',
    'Apr',
    'May',
    'Jun',
    'Jul',
    'Aug',
    'Sep',
    'Oct',
    'Nov',
    'Dec',
  ];
  return '${months[date.month - 1]} ${date.day}, ${date.year}';
}
