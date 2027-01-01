import { Module } from '@nestjs/common';
import { LibService, Other } from './lib.service';
import { LibController } from './lib.controller';

@Module({
  controllers: [LibController],
  providers: [LibService, Other],
  exports: [LibService, Other],
})
export class LibModule {}
