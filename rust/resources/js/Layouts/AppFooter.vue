<script setup lang="ts">
import { ref } from 'vue'
import Modal from '../Components/Modal.vue'
import { trans, transChoice } from '../app.i18n'
import { useShared } from '../Composables/useShared'
import logo from './images/monica.svg'

/** Monica 4.x's partials/footer, with partials/check's new-version modal. */
const { htmldir, version, supportEmailAddress, newVersion } = useShared()
const showVersion = ref(false)
</script>

<template>
  <footer class="ph3 ph5-ns pb4 cf w-100">
    <div class="mw9 center">
      <div class="flex f6">
        <div :class="[htmldir === 'ltr' ? 'fl' : 'fr', 'w-40-ns w-100 pa2 bt b--gray-monica pt3']">
          <ul>
            <li class="di mr2">
              {{ trans('app.footer_remarks') }}
              <a :href="`mailto:${supportEmailAddress}`">{{ trans('app.footer_send_email') }}</a>
            </li>{{ ' ' }}
            <li class="di mr2"><a href="https://monicahq.com/privacy" hreflang="en">{{ trans('app.footer_privacy') }}</a></li>{{ ' ' }}
            <li class="di"><a href="https://tinyletter.com/monicahq" hreflang="en">{{ trans('app.footer_newsletter') }}</a></li>
          </ul>
        </div>

        <div :class="[htmldir === 'ltr' ? 'fl' : 'fr', 'w-20-ns w-100 pa2 tc bt b--gray-monica pt3']">
          <img :src="logo" width="20" height="21">
        </div>

        <div :class="[htmldir === 'ltr' ? 'fl tr' : 'fr tl', 'w-40-ns w-100 pa2 bt b--gray-monica pt3']">
          <ul>
            <li class="di"><a href="https://monicahq.com/changelog" hreflang="en">{{ trans('app.footer_release') }}</a></li>{{ ' ' }}
            <li class="di ml2"><a href="https://github.com/monicahq/monica">{{ trans('app.footer_source_code') }}</a></li>{{ ' ' }}
            <li v-if="version !== ''" class="di ml2">{{ trans('app.footer_version', { version }) }}</li>{{ ' ' }}
            <li v-if="newVersion">
              <a href="#showVersion" class="badge badge-success" @click.prevent="showVersion = true">
                {{ trans('app.footer_new_version') }}
              </a>
            </li>
          </ul>
        </div>
      </div>
    </div>

    <Modal v-if="newVersion" v-model="showVersion" class="show-version" :title="trans('app.footer_modal_version_whats_new')">
      <p>
        {{ transChoice('app.footer_modal_version_release_away', newVersion.releases_behind, { number: newVersion.releases_behind }) }}
      </p>
      <!-- Release notes are HTML that Monica's own version check stores, as 4.x printed them. -->
      <div v-html="newVersion.release_notes" />
      <template #button>
        <button type="button" class="btn btn-secondary" @click="showVersion = false">{{ trans('app.close') }}</button>
      </template>
    </Modal>
  </footer>
</template>
