const String kDistribution = String.fromEnvironment(
  'DISTRIBUTION',
  defaultValue: 'github',
);
const bool kIsFdroidBuild = kDistribution == 'fdroid';
const bool kSelfUpdateEnabled = !kIsFdroidBuild;
const String kDistributionLabel =
    kIsFdroidBuild ? 'F-Droid (FOSS)' : 'GitHub';
