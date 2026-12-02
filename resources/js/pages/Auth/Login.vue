<script setup lang="ts">
import { Form, Link } from '@inertiajs/vue3';
import AuthCard from '@/components/auth/AuthCard.vue';
import AuthHeader from '@/components/auth/AuthHeader.vue';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { PasswordInput } from '@/components/ui/password-input';
</script>

<template>
    <main class="min-h-dvh bg-muted/30 px-4 text-foreground">
        <AuthCard>
            <AuthHeader title="Sign In" subtitle="Sign in to your account" />

            <Form
                v-slot="{ errors, processing }"
                action="/login"
                method="post"
                :reset-on-error="['password']"
                class="space-y-6"
            >
                <div class="flex flex-col gap-2">
                    <Label for="email">Email</Label>
                    <Input
                        id="email"
                        name="email"
                        type="email"
                        placeholder="your@email.com"
                        required
                        autocomplete="email"
                        :aria-invalid="errors.email ? true : undefined"
                    />
                    <p v-if="errors.email" class="text-sm text-destructive">{{ errors.email }}</p>
                </div>

                <div class="flex flex-col gap-2">
                    <Label for="password">Password</Label>
                    <PasswordInput id="password" name="password" required autocomplete="current-password" />
                    <p v-if="errors.password" class="text-sm text-destructive">{{ errors.password }}</p>
                </div>

                <Button type="submit" size="lg" class="w-full" :disabled="processing">
                    {{ processing ? 'Signing in...' : 'Sign In' }}
                </Button>

                <p class="text-center text-sm leading-6 text-muted-foreground sm:text-base">
                    Don't have an account?
                    <Link href="/register" class="text-primary hover:text-primary-hover hover:underline">Register</Link>
                </p>
            </Form>
        </AuthCard>
    </main>
</template>
