import { Module } from '@nestjs/common';
import { SharedService, SharedUnused } from './shared.service';

@Module({
  providers: [SharedService, SharedUnused],
  exports: [SharedService, SharedUnused],
})
export class SharedModule {}
