import 'package:flutter/material.dart';
import '../icons/brand_icon.dart';
import '../theme/glass.dart';
import '../theme/rp_tokens.dart';

class PrivacyOverlay extends StatelessWidget {
  const PrivacyOverlay({super.key, required this.tokens});

  final RpTokens tokens;

  @override
  Widget build(BuildContext context) {
    return Positioned.fill(
      child: FrostedSurface(
        tokens: tokens,
        borderRadius: 0,
        blurSigma: 24,
        backgroundColor: tokens.scaffold.withValues(alpha: 0.78),
        borderColor: Colors.transparent,
        child: Center(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              EclipseFoldLogo(tokens: tokens, size: 64, micro: false),
              const SizedBox(height: 16),
              Text(
                'Renewpane',
                style: Theme.of(context).textTheme.titleLarge,
              ),
              const SizedBox(height: 6),
              Text(
                'Prices hidden',
                style: Theme.of(context).textTheme.bodyMedium,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
