import { Injectable, OnModuleInit } from '@nestjs/common';

@Injectable()
export class LifecycleService implements OnModuleInit {
  onModuleInit(): void {}
}
