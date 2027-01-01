import { Module } from '@nestjs/common';

@Module({})
export class RootModule {
  static forRoot(options: { providers: unknown[] }) {
    return { module: RootModule, providers: options.providers };
  }
}
