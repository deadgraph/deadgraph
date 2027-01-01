import { Injectable } from '@nestjs/common';
import { Cron } from '@nestjs/schedule';
import { OnEvent } from '@nestjs/event-emitter';
import { Process, Processor } from '@nestjs/bull';

@Injectable()
export class CronService {
  @Cron('0 * * * *')
  run(): void {}
}

@Injectable()
export class EventListener {
  @OnEvent('user.created')
  handle(): void {}
}

@Processor('queue')
export class QueueConsumer {
  @Process('job')
  work(): void {}
}
