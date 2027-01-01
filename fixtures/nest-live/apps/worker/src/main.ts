import { NestFactory } from '@nestjs/core';
import { WorkerModule } from './worker.module';

NestFactory.create(WorkerModule).then((app) => app.listen(4000));
