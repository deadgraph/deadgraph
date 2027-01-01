import { Injectable } from '@nestjs/common';
import { Cron } from '@nestjs/schedule';

@Injectable()
export class WorkerService {
  @Cron('*/5 * * * *')
  tick(): void {}
}
