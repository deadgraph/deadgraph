import { Module } from '@nestjs/common';
import { AppService } from './app.service';
import { MailModule } from './mail/mail.module';

@Module({ imports: [MailModule], providers: [AppService] })
export class AppModule {}
