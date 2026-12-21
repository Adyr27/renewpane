import '../core/ffi/dto.dart';
import '../theme/rp_tokens.dart';

class ShotSpec {
  const ShotSpec({
    this.themeMode = RpThemeMode.dark,
    this.surfaceStyle = SurfaceStyle.liquidGlass,
    this.preset,
    this.accent = GlassAccentId.clearGlass,
    this.tab = 0,
    this.onboardingStep = OnboardingStep.completed,
    this.frost = false,
    this.largeText = false,
    this.paydaySplit =
        const PaydaySplitConfig(enabled: false, dayA: 15, dayB: 30),
    this.fixture = 'rich',
    this.fakeUpdate = false,
  });

  final RpThemeMode themeMode;
  final SurfaceStyle surfaceStyle;
  final GlassPresetId? preset;
  final GlassAccentId accent;
  final int tab;
  final OnboardingStep onboardingStep;
  final bool frost;
  final bool largeText;
  final PaydaySplitConfig paydaySplit;
  final String fixture;
  final bool fakeUpdate;
}
