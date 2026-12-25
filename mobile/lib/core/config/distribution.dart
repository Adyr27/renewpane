const String kDistribution = String.fromEnvironment(
  'DISTRIBUTION',
  defaultValue: 'github',
);
const bool kIsFossBuild = kDistribution == 'foss' || kDistribution == 'fdroid';
const bool kSelfUpdateEnabled = !kIsFossBuild;
const String kDistributionLabel = kIsFossBuild ? 'FOSS' : 'GitHub';
