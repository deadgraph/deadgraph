import { Module } from '@nestjs/common';

function buildProviders(): unknown[] {
  return [];
}

// The providers list is not static, so this module is skipped with a warning.
@Module({ providers: buildProviders() })
export class DynamicModule {}

class SkippedService {}
export const skipped = SkippedService;
