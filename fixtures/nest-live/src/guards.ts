import { Injectable } from '@nestjs/common';

@Injectable()
export class AuthGuard {
  canActivate(): boolean {
    return true;
  }
}

@Injectable()
export class RolesGuard {
  canActivate(): boolean {
    return true;
  }
}

@Injectable()
export class LogInterceptor {
  intercept(): void {}
}
