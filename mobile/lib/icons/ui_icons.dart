import 'package:flutter/material.dart';
import 'package:flutter_svg/flutter_svg.dart';

class UiIcon extends StatelessWidget {
  const UiIcon(this.name, {super.key, this.size = 22, this.color});

  final String name;
  final double size;
  final Color? color;

  static const Map<String, String> _paths = {
    'home':
        'M3 10.5L12 3L21 10.5V20C21 20.55 20.55 21 20 21H15V14H9V21H4C3.45 21 3 20.55 3 20V10.5Z',
    'calendar':
        'M7 2V5M17 2V5M3 9H21M5 4H19C20.1 4 21 4.9 21 6V19C21 20.1 20.1 21 19 21H5C3.9 21 3 20.1 3 19V6C3 4.9 3.9 4 5 4Z',
    'bills':
        'M6 3H18C19.1 3 20 3.9 20 5V21L17 19L14 21L12 19.5L10 21L7 19L4 21V5C4 3.9 4.9 3 6 3ZM8 8H16M8 12H16M8 16H13',
    'settings':
        'M12 15A3 3 0 1 0 12 9A3 3 0 1 0 12 15ZM19.4 15A1.65 1.65 0 0 0 19.73 16.82L19.79 16.88A2 2 0 1 1 16.96 19.71L16.9 19.65A1.65 1.65 0 0 0 15.08 19.32A1.65 1.65 0 0 0 14 20.84V21A2 2 0 1 1 10 21V20.91A1.65 1.65 0 0 0 8.92 19.4A1.65 1.65 0 0 0 7.1 19.73L7.04 19.79A2 2 0 1 1 4.21 16.96L4.27 16.9A1.65 1.65 0 0 0 4.6 15.08A1.65 1.65 0 0 0 3.08 14H3A2 2 0 1 1 3 10H3.09A1.65 1.65 0 0 0 4.6 8.92A1.65 1.65 0 0 0 4.27 7.1L4.21 7.04A2 2 0 1 1 7.04 4.21L7.1 4.27A1.65 1.65 0 0 0 8.92 4.6H9A1.65 1.65 0 0 0 10 3.08V3A2 2 0 1 1 14 3V3.09A1.65 1.65 0 0 0 15.08 4.6A1.65 1.65 0 0 0 16.9 4.27L16.96 4.21A2 2 0 1 1 19.79 7.04L19.73 7.1A1.65 1.65 0 0 0 19.4 8.92V9A1.65 1.65 0 0 0 20.92 10H21A2 2 0 1 1 21 14H20.91A1.65 1.65 0 0 0 19.4 15Z',
    'plus': 'M12 5V19M5 12H19',
    'eye':
        'M2 12S5.5 5 12 5S22 12 22 12S18.5 19 12 19S2 12 2 12ZM12 15A3 3 0 1 0 12 9A3 3 0 1 0 12 15Z',
    'eye_off':
        'M17.94 17.94A10.07 10.07 0 0 1 12 19C5.5 19 2 12 2 12A18.45 18.45 0 0 1 6.06 6.94M9.9 4.24A9.12 9.12 0 0 1 12 4C18.5 4 22 12 22 12A18.5 18.5 0 0 1 19.84 15.16M1 1L23 23',
    'search': 'M11 19A8 8 0 1 0 11 3A8 8 0 1 0 11 19ZM21 21L16.65 16.65',
    'chevron_left': 'M15 18L9 12L15 6',
    'chevron_right': 'M9 18L15 12L9 6',
    'check': 'M20 6L9 17L4 12',
    'close': 'M18 6L6 18M6 6L18 18',
    'bell':
        'M18 8A6 6 0 0 0 6 8C6 15 3 17 3 17H21C21 17 18 15 18 8ZM13.73 21A2 2 0 0 1 10.27 21',
    'shield':
        'M12 22S20 18 20 12V5L12 2L4 5V12C4 18 12 22 12 22Z',
    'download':
        'M21 15V19C21 20.1 20.1 21 19 21H5C3.9 21 3 20.1 3 19V15M7 10L12 15L17 10M12 15V3',
    'upload':
        'M21 15V19C21 20.1 20.1 21 19 21H5C3.9 21 3 20.1 3 19V15M17 8L12 3L7 8M12 3V15',
    'sparkle':
        'M12 2L14.5 9.5L22 12L14.5 14.5L12 22L9.5 14.5L2 12L9.5 9.5L12 2Z',
    'trash':
        'M3 6H21M19 6V20C19 21 18 22 17 22H7C6 22 5 21 5 20V6M8 6V4C8 3 9 2 10 2H14C15 2 16 3 16 4V6',
  };

  @override
  Widget build(BuildContext context) {
    final c = color ?? IconTheme.of(context).color ?? const Color(0xFFF3F1EC);
    final hex =
        '#${c.toARGB32().toRadixString(16).padLeft(8, '0').substring(2).toUpperCase()}';
    final path = _paths[name] ?? _paths['sparkle']!;
    final svg =
        '<svg viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg">'
        '<path d="$path" stroke="$hex" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>'
        '</svg>';
    return SvgPicture.string(
      svg,
      width: size,
      height: size,
    );
  }
}
