import { Global, Module } from '@nestjs/common';
import { GlobalUnused } from './global.service';

@Global()
@Module({
  providers: [GlobalUnused],
  exports: [GlobalUnused],
})
export class GlobalModule {}
